//! 가짜 Tailscale. CLI 인자를 보고 정해 둔 답을 돌려주고, 받은 명령을 적어 둔다.

use std::path::PathBuf;
use std::sync::Mutex;

use serde_json::json;

use crate::platform::DesktopOs;
use crate::process::{CommandSpec, ProcessError, ProcessOutput, ProcessRunner, RunEnd, RunLimits};
use crate::tailscale::control::driver::Controller;
use crate::tailscale::control::env::{AppLauncher, TailscaleEnv};

pub(super) const CLI: &str = "/fake/bin/tailscale";
const TRAY: &str = "/fake/Tailscale/tailscale-ipn.exe";
pub(super) const LOGIN_URL: &str = "https://login.tailscale.com/a/abc123";
pub(super) const HOME: &str = "1a2b";
pub(super) const WORK: &str = "3c4d";

/// `switch --list` 가 답하는 방식.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Listing {
    Json,
    /// `--json` 을 모르는 옛 버전.
    TableOnly,
    Denied,
    /// 성공으로 끝나지만 목록으로 읽을 수 없는 출력을 낸다.
    Unreadable,
}

/// `up` 이 하는 일.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Up {
    Connects,
    /// 로그인 주소를 내고 멈춘다(실행기가 문구를 보고 끝낸다).
    PromptsLogin,
    /// 제한 시간에 걸린다. 그 뒤 상태를 이 횟수만큼 읽는 동안 `Starting` 이다.
    TimesOut {
        starting_reads: usize,
    },
    FlagsRequired,
    Denied,
    /// 이 표준 오류를 내고 실패한다. 상태는 그대로다.
    Fails {
        stderr: &'static str,
    },
}

/// 가짜 Tailscale 의 속 상태.
pub(super) struct World {
    pub(super) backend: &'static str,
    /// `status --json` 이 실패하며 내는 표준 오류.
    pub(super) status_failure: Option<&'static str>,
    pub(super) auth_url: &'static str,
    /// 현재 계정 id. 없으면 빈 프로필이다.
    pub(super) selected: Option<&'static str>,
    pub(super) listing: Listing,
    pub(super) up: Up,
    /// `switch <id>` 가 끝난 뒤의 `BackendState`.
    pub(super) after_switch: &'static str,
    /// `switch <id>` 가 계정을 바꾸지 못하고 내는 표준 오류.
    pub(super) switch_failure: Option<&'static str>,
    /// `switch <id>` 뒤로 `switch --list` 가 답하는 방식. `None` 이면 그대로다.
    pub(super) listing_after_switch: Option<Listing>,
    /// 남은 `Starting` 응답 수. 다 쓰면 `Running` 이 된다.
    pub(super) starting_reads: usize,
    pub(super) tray_running: bool,
    /// `tasklist` 가 실패한다(떠 있는지 알 수 없다).
    pub(super) tasklist_fails: bool,
    /// 트레이 앱을 띄우면 바뀌는 `BackendState`.
    pub(super) after_tray_launch: Option<&'static str>,
    /// `open` 이 실패하는 횟수.
    pub(super) open_failures: usize,
}

impl Default for World {
    fn default() -> Self {
        Self {
            backend: "Running",
            status_failure: None,
            auth_url: "",
            selected: Some(HOME),
            listing: Listing::Json,
            up: Up::Connects,
            after_switch: "Running",
            switch_failure: None,
            listing_after_switch: None,
            starting_reads: 0,
            tray_running: true,
            tasklist_fails: false,
            after_tray_launch: None,
            open_failures: 0,
        }
    }
}

/// 가짜 Tailscale. 받은 명령을 적어 두고 속 상태에 맞게 답한다.
pub(super) struct FakeTailscale {
    world: Mutex<World>,
    calls: Mutex<Vec<String>>,
    /// `up` 과 `switch <id>` 에 쓰인 명령과 한도.
    changes: Mutex<Vec<(CommandSpec, RunLimits)>>,
}

impl FakeTailscale {
    fn new(world: World) -> Self {
        Self {
            world: Mutex::new(world),
            calls: Mutex::default(),
            changes: Mutex::default(),
        }
    }

    pub(super) fn calls(&self) -> Vec<String> {
        self.calls.lock().expect("잠금").clone()
    }

    pub(super) fn count(&self, line: &str) -> usize {
        self.calls().iter().filter(|call| *call == line).count()
    }

    pub(super) fn changes(&self) -> Vec<(CommandSpec, RunLimits)> {
        self.changes.lock().expect("잠금").clone()
    }

    fn answer(&self, spec: &CommandSpec, limits: &RunLimits) -> ProcessOutput {
        let args: Vec<&str> = spec.args.iter().map(String::as_str).collect();
        let mut world = self.world.lock().expect("잠금");
        match (program_name(spec).as_str(), args.as_slice()) {
            ("tailscale", ["status", "--json"]) => status_reply(&mut world),
            ("tailscale", ["switch", "--list", "--json"]) => list_json_reply(&world),
            ("tailscale", ["switch", "--list"]) => exited(0, &table(&world), ""),
            ("tailscale", ["up"]) => {
                self.record_change(spec, limits);
                up_reply(&mut world)
            }
            ("tailscale", ["switch", id]) => {
                self.record_change(spec, limits);
                if let Some(stderr) = world.switch_failure {
                    return exited(1, "", stderr);
                }
                world.selected = Some(if *id == WORK { WORK } else { HOME });
                world.backend = world.after_switch;
                if let Some(listing) = world.listing_after_switch {
                    world.listing = listing;
                }
                exited(0, "Success.\n", "")
            }
            ("tasklist.exe", _) if world.tasklist_fails => exited(1, "", "ERROR: Access denied\n"),
            ("tasklist.exe", _) => exited(0, &tasklist(&world), ""),
            ("open", _) if world.open_failures > 0 => {
                world.open_failures -= 1;
                exited(1, "", "Unable to find application\n")
            }
            ("open", _) => exited(0, "", ""),
            (program, args) => panic!("예상하지 못한 명령: {program} {args:?}"),
        }
    }

    fn record_change(&self, spec: &CommandSpec, limits: &RunLimits) {
        self.changes
            .lock()
            .expect("잠금")
            .push((spec.clone(), *limits));
    }
}

impl ProcessRunner for FakeTailscale {
    async fn run(
        &self,
        spec: &CommandSpec,
        limits: &RunLimits,
    ) -> Result<ProcessOutput, ProcessError> {
        let line = match program_name(spec).as_str() {
            "tailscale" => spec.args.join(" "),
            program => format!("{program} {}", spec.args.join(" ")),
        };
        self.calls.lock().expect("잠금").push(line);
        Ok(self.answer(spec, limits))
    }

    fn launch(&self, spec: &CommandSpec) -> Result<(), ProcessError> {
        let line = format!("launch {}", program_name(spec));
        self.calls.lock().expect("잠금").push(line);
        let mut world = self.world.lock().expect("잠금");
        world.tray_running = true;
        if let Some(state) = world.after_tray_launch {
            world.backend = state;
            world.status_failure = None;
        }
        Ok(())
    }
}

fn program_name(spec: &CommandSpec) -> String {
    spec.program
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default()
        .to_string()
}

fn exited(code: i32, stdout: &str, stderr: &str) -> ProcessOutput {
    ProcessOutput {
        end: RunEnd::Exited(Some(code)),
        stdout: stdout.as_bytes().to_vec(),
        stderr: stderr.as_bytes().to_vec(),
    }
}

fn ended(end: RunEnd, stderr: &str) -> ProcessOutput {
    ProcessOutput {
        end,
        stdout: Vec::new(),
        stderr: stderr.as_bytes().to_vec(),
    }
}

fn status_reply(world: &mut World) -> ProcessOutput {
    if let Some(stderr) = world.status_failure {
        return exited(1, "", stderr);
    }
    if world.backend == "Starting" {
        if world.starting_reads == 0 {
            world.backend = "Running";
        } else {
            world.starting_reads -= 1;
        }
    }
    let body = json!({
        "BackendState": world.backend,
        "AuthURL": world.auth_url,
        "CurrentTailnet": { "Name": "example.com" }
    });
    exited(0, &body.to_string(), "")
}

fn list_json_reply(world: &World) -> ProcessOutput {
    match world.listing {
        Listing::TableOnly => exited(2, "", "flag provided but not defined: -json\n"),
        Listing::Denied => exited(
            1,
            "",
            "Access denied: profiles access denied\n\nUse 'sudo tailscale switch --list' to not require root.\n",
        ),
        Listing::Unreadable => exited(0, "not a list\n", ""),
        Listing::Json => {
            let rows = json!([
                { "id": HOME, "nickname": "user@example.com", "tailnet": "example.com",
                  "account": "user@example.com", "selected": world.selected == Some(HOME) },
                { "id": WORK, "nickname": "work", "tailnet": "example-tailnet",
                  "account": "user1234@github", "selected": world.selected == Some(WORK) }
            ]);
            exited(0, &rows.to_string(), "")
        }
    }
}

fn table(world: &World) -> String {
    let mark = |id: &str| if world.selected == Some(id) { "*" } else { "" };
    format!(
        "ID    Tailnet          Account\n\
         {HOME}  example.com      user@example.com{}\n\
         {WORK}  example-tailnet  user1234@github{}\n",
        mark(HOME),
        mark(WORK)
    )
}

fn up_reply(world: &mut World) -> ProcessOutput {
    match world.up {
        Up::Connects => {
            world.backend = "Running";
            exited(0, "", "")
        }
        Up::PromptsLogin => {
            world.backend = "NeedsLogin";
            world.auth_url = LOGIN_URL;
            ended(RunEnd::StoppedOnStderr, "\nTo authenticate, visit:\n\n")
        }
        Up::TimesOut { starting_reads } => {
            world.backend = "Starting";
            world.starting_reads = starting_reads;
            ended(RunEnd::TimedOut, "")
        }
        Up::FlagsRequired => exited(
            1,
            "",
            "Error: changing settings via 'tailscale up' requires mentioning all\nnon-default flags.\n",
        ),
        Up::Denied => exited(
            1,
            "",
            "Access denied: prefs write access denied\n\nUse 'sudo tailscale up' to not require root.\n",
        ),
        Up::Fails { stderr } => exited(1, "", stderr),
    }
}

fn tasklist(world: &World) -> String {
    if world.tray_running {
        "\"tailscale-ipn.exe\",\"1234\",\"Console\",\"1\",\"12,345 K\"\r\n".to_string()
    } else {
        "INFO: No tasks are running which match the specified criteria.\r\n".to_string()
    }
}

pub(super) fn mac_env() -> TailscaleEnv {
    TailscaleEnv {
        os: DesktopOs::Macos,
        cli: Some(PathBuf::from(CLI)),
        app: Some(AppLauncher::MacBundle),
        system_root: PathBuf::from("/fake/Windows"),
    }
}

pub(super) fn windows_env() -> TailscaleEnv {
    TailscaleEnv {
        os: DesktopOs::Windows,
        app: Some(AppLauncher::WindowsTray {
            exe: PathBuf::from(TRAY),
        }),
        ..mac_env()
    }
}

pub(super) fn controller(env: TailscaleEnv, world: World) -> Controller<FakeTailscale> {
    Controller::new(FakeTailscale::new(world), env)
}

pub(super) fn mac(world: World) -> Controller<FakeTailscale> {
    controller(mac_env(), world)
}

pub(super) fn stopped() -> World {
    World {
        backend: "Stopped",
        ..World::default()
    }
}
