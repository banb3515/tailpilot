//! 가짜 창구. 받은 명령을 적어 두고 정해 둔 대로 답한다. `manager/tests.rs` 도 같이 쓴다.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use crate::local_host::system::{HostEnv, HostOs, HostSystem};
use crate::process::{CommandSpec, ProcessError, ProcessOutput, ProcessRunner, RunEnd, RunLimits};

pub(in crate::local_host) const MAC_BUNDLE: &str = "/Applications/TailRemote.app";
pub(in crate::local_host) const MAC_EXECUTABLE: &str =
    "/Applications/TailRemote.app/Contents/MacOS/TailRemote";
pub(in crate::local_host) const HOME: &str = "/Users/tester";
pub(in crate::local_host) const WINDOWS_ROOT: &str = "/fake/Windows";
pub(in crate::local_host) const PROGRAM_FILES: &str = "/fake/Program Files";

/// `start` 가 하는 일.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::local_host) enum StartBehavior {
    /// 바로 끝나고 호스트가 뜬다.
    Succeeds,
    /// 오래 걸린다. 포트는 이 횟수만큼 더 확인한 뒤부터 답하고(`None` 이면 끝내 답하지 않는다),
    /// CLI 는 `exits_after` 뒤에 성공으로 끝난다(`None` 이면 제한 시간에 걸린다).
    Slow {
        listens_after_checks: Option<usize>,
        exits_after: Option<Duration>,
    },
    /// 이 표준 오류를 내고 실패한다.
    Fails { stderr: &'static str },
    /// 실행 파일을 띄우지 못한다.
    CannotSpawn,
}

/// Windows 서비스의 상태 번호와 시작 유형 번호.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::local_host) struct FakeService {
    pub(in crate::local_host) state: u32,
    pub(in crate::local_host) start_type: u32,
}

struct World {
    listening: bool,
    /// 포트가 답하기까지 남은 확인 횟수.
    checks_until_listening: Option<usize>,
}

/// 가짜 창구. 받은 명령을 적어 두고 정해 둔 대로 답한다.
pub(in crate::local_host) struct FakeSystem {
    files: HashMap<PathBuf, String>,
    /// `HKLM` / `HKCU` 로 시작하는 키의 `reg query` 출력.
    registry: HashMap<&'static str, String>,
    service: Option<FakeService>,
    start: StartBehavior,
    open_succeeds: bool,
    world: Mutex<World>,
    calls: Mutex<Vec<String>>,
    /// `start` 에 쓰인 명령과 한도.
    starts: Mutex<Vec<(CommandSpec, RunLimits)>>,
}

impl FakeSystem {
    pub(in crate::local_host) fn new() -> Self {
        Self {
            files: HashMap::new(),
            registry: HashMap::new(),
            service: None,
            start: StartBehavior::Succeeds,
            open_succeeds: true,
            world: Mutex::new(World {
                listening: false,
                checks_until_listening: None,
            }),
            calls: Mutex::default(),
            starts: Mutex::default(),
        }
    }

    /// 글이 든 파일을 둔다.
    pub(in crate::local_host) fn with_text(mut self, path: impl Into<PathBuf>, text: &str) -> Self {
        self.files.insert(path.into(), text.to_string());
        self
    }

    /// 실행 파일을 둔다.
    pub(in crate::local_host) fn with_file(self, path: impl Into<PathBuf>) -> Self {
        self.with_text(path, "")
    }

    /// macOS 의 기본 위치에 번들을 설치한다.
    pub(in crate::local_host) fn with_mac_install(self, version: &str) -> Self {
        self.with_mac_bundle(MAC_BUNDLE, "com.reddawn.tailremote", version)
            .with_file(MAC_EXECUTABLE)
    }

    /// 번들의 `Info.plist` 만 둔다.
    pub(in crate::local_host) fn with_mac_bundle(
        self,
        bundle: &str,
        bundle_id: &str,
        version: &str,
    ) -> Self {
        let info = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\">\n<dict>\n\
             <key>CFBundleIdentifier</key>\n<string>{bundle_id}</string>\n\
             <key>CFBundleShortVersionString</key>\n<string>{version}</string>\n\
             </dict>\n</plist>\n"
        );
        self.with_text(Path::new(bundle).join("Contents/Info.plist"), &info)
    }

    /// Windows 의 기본 위치에 설치한다(레지스트리에는 버전만).
    pub(in crate::local_host) fn with_windows_install(self, version: &str) -> Self {
        self.with_file(windows_default_executable())
            .with_registry("HKLM", &format!("    Version    REG_SZ    {version}\r\n"))
    }

    pub(in crate::local_host) fn with_registry(mut self, hive: &'static str, values: &str) -> Self {
        let output = format!("\r\n{hive}\\Software\\TailRemote\r\n{values}");
        self.registry.insert(hive, output);
        self
    }

    pub(in crate::local_host) fn with_service(mut self, state: u32, start_type: u32) -> Self {
        self.service = Some(FakeService { state, start_type });
        self
    }

    pub(in crate::local_host) fn with_start(mut self, start: StartBehavior) -> Self {
        self.start = start;
        self
    }

    pub(in crate::local_host) fn listening(self) -> Self {
        self.world.lock().expect("잠금").listening = true;
        self
    }

    pub(in crate::local_host) fn failing_open(mut self) -> Self {
        self.open_succeeds = false;
        self
    }

    pub(in crate::local_host) fn calls(&self) -> Vec<String> {
        self.calls.lock().expect("잠금").clone()
    }

    pub(in crate::local_host) fn starts(&self) -> Vec<(CommandSpec, RunLimits)> {
        self.starts.lock().expect("잠금").clone()
    }

    fn record(&self, verb: &str, spec: &CommandSpec) {
        let name = program_name(spec);
        let line = format!("{verb} {name} {}", spec.args.join(" "));
        self.calls
            .lock()
            .expect("잠금")
            .push(line.trim().to_string());
    }

    /// 호스트 실행 파일에는 `start` 말고 아무것도 넘어오면 안 된다.
    async fn run_host(
        &self,
        spec: &CommandSpec,
        limits: &RunLimits,
    ) -> Result<ProcessOutput, ProcessError> {
        assert_eq!(spec.args, ["start"], "호스트에는 start 만 넘긴다");
        self.starts
            .lock()
            .expect("잠금")
            .push((spec.clone(), *limits));
        match self.start {
            StartBehavior::Succeeds => {
                self.world.lock().expect("잠금").listening = true;
                Ok(exited(
                    0,
                    "URL:      https://desk.tail1234.ts.net:7443\n",
                    "",
                ))
            }
            StartBehavior::Slow {
                listens_after_checks,
                exits_after,
            } => {
                self.world.lock().expect("잠금").checks_until_listening = listens_after_checks;
                // 실제 실행기처럼, 스스로 끝나지 않으면 한도까지 기다렸다가 끝낸다.
                tokio::time::sleep(exits_after.unwrap_or(limits.limit)).await;
                let end = match exits_after {
                    Some(_) => RunEnd::Exited(Some(0)),
                    None => RunEnd::TimedOut,
                };
                Ok(ProcessOutput {
                    end,
                    stdout: Vec::new(),
                    stderr: Vec::new(),
                })
            }
            StartBehavior::Fails { stderr } => Ok(exited(1, "", stderr)),
            StartBehavior::CannotSpawn => Err(ProcessError::NotFound),
        }
    }

    fn run_tool(&self, name: &str, spec: &CommandSpec) -> ProcessOutput {
        let first = spec.args.first().map(String::as_str);
        match (name, first) {
            ("reg.exe", Some("query")) => self.reg_reply(&spec.args[1]),
            ("sc.exe", Some(verb)) => self.sc_reply(verb),
            ("open", _) if self.open_succeeds => exited(0, "", ""),
            ("open", _) => exited(1, "", "Unable to find application\n"),
            other => panic!("예상하지 못한 명령: {other:?} {:?}", spec.args),
        }
    }

    fn reg_reply(&self, key: &str) -> ProcessOutput {
        const NOT_FOUND: &str =
            "ERROR: The system was unable to find the specified registry key or value.\r\n";
        let hive = key.split('\\').next().unwrap_or_default();
        match self.registry.get(hive) {
            Some(output) => exited(0, output, ""),
            None => exited(1, "", NOT_FOUND),
        }
    }

    fn sc_reply(&self, verb: &str) -> ProcessOutput {
        /// 서비스가 없을 때 `sc.exe` 가 내는 종료 코드.
        const SERVICE_DOES_NOT_EXIST: i32 = 1060;
        let Some(service) = self.service else {
            return exited(
                SERVICE_DOES_NOT_EXIST,
                "[SC] OpenService FAILED 1060:\r\n",
                "",
            );
        };
        let line = if verb == "query" {
            let name = if service.state == 4 {
                "RUNNING"
            } else {
                "STOPPED"
            };
            format!("        STATE              : {}  {name}\r\n", service.state)
        } else {
            let name = if service.start_type == 4 {
                "DISABLED"
            } else {
                "AUTO_START"
            };
            format!(
                "        START_TYPE         : {}   {name}\r\n",
                service.start_type
            )
        };
        exited(0, &format!("SERVICE_NAME: TailRemote\r\n{line}"), "")
    }
}

impl ProcessRunner for FakeSystem {
    async fn run(
        &self,
        spec: &CommandSpec,
        limits: &RunLimits,
    ) -> Result<ProcessOutput, ProcessError> {
        self.record("run", spec);
        let name = program_name(spec);
        if name == "TailRemote" || name == "TailRemote.exe" {
            return self.run_host(spec, limits).await;
        }
        Ok(self.run_tool(&name, spec))
    }

    fn launch(&self, spec: &CommandSpec) -> Result<(), ProcessError> {
        self.record("launch", spec);
        Ok(())
    }
}

impl HostSystem for FakeSystem {
    fn read_text(&self, path: &Path) -> Option<String> {
        self.files.get(path).cloned()
    }

    fn is_file(&self, path: &Path) -> bool {
        self.files.contains_key(path)
    }

    async fn is_listening(&self) -> bool {
        let mut world = self.world.lock().expect("잠금");
        match world.checks_until_listening {
            Some(0) => world.listening = true,
            Some(left) => world.checks_until_listening = Some(left - 1),
            None => {}
        }
        world.listening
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

pub(in crate::local_host) fn windows_default_executable() -> PathBuf {
    Path::new(PROGRAM_FILES)
        .join("TailRemote")
        .join("TailRemote.exe")
}

pub(in crate::local_host) fn mac_env() -> HostEnv {
    HostEnv {
        os: Some(HostOs::Macos),
        home_dir: Some(PathBuf::from(HOME)),
        program_files: Vec::new(),
        system_root: PathBuf::from(WINDOWS_ROOT),
    }
}

pub(in crate::local_host) fn windows_env() -> HostEnv {
    HostEnv {
        os: Some(HostOs::Windows),
        home_dir: None,
        program_files: vec![PathBuf::from(PROGRAM_FILES)],
        system_root: PathBuf::from(WINDOWS_ROOT),
    }
}
