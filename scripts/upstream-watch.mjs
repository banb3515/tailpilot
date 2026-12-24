#!/usr/bin/env node
// GitHub Actions 워크플로가 부르는 도우미. 사용법은 USAGE 를 본다.
// 출력은 `이름=값` 줄이라 그대로 $GITHUB_OUTPUT 에 붙일 수 있다.

import fs from "node:fs";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { validateContract } from "./lib/contract-check.mjs";
import { issueTitle, planWatch, renderIssueBody } from "./lib/upstream-watch.mjs";

export const EXIT_OK = 0;
export const EXIT_ERROR = 2;

export const DEFAULT_CONTRACT_PATH = fileURLToPath(new URL("../upstream/contract.json", import.meta.url));
export const ISSUE_TITLE_FILE = "title.txt";
export const ISSUE_BODY_FILE = "body.md";

const USAGE = `사용법:
  node scripts/upstream-watch.mjs tested
      계약이 검증한 원본을 출력한다: repo=, tag=
  git ls-remote --tags --refs <원본 URL> | node scripts/upstream-watch.mjs plan
      가장 새 정식 릴리스와 비교한다: repo=, tested=, latest=, newer=true|false
  node scripts/upstream-watch.mjs issue <검사 결과.json> <태그> <출력 디렉터리> [--run-url <URL>]
      이슈 제목(${ISSUE_TITLE_FILE})과 본문(${ISSUE_BODY_FILE})을 출력 디렉터리에 쓴다

공통 옵션: --contract <파일> (기본: upstream/contract.json)
`;

function readJson(filePath, label) {
  let text;
  try {
    text = fs.readFileSync(filePath, "utf8");
  } catch (error) {
    throw new Error(`${label}을 읽지 못했다: ${filePath} (${error.code ?? error.message})`);
  }
  try {
    return JSON.parse(text);
  } catch (error) {
    throw new Error(`${label}이 JSON 이 아니다: ${filePath} (${error.message})`);
  }
}

function loadContract(contractPath) {
  const contract = readJson(contractPath, "계약 파일");
  const problems = validateContract(contract);
  if (problems.length > 0) throw new Error(`계약 파일 형식 오류: ${problems.join("; ")}`);
  return contract;
}

/** 값을 가진 옵션(--이름 값)을 떼어 내고 나머지 위치 인자와 함께 돌려준다. */
function splitOptions(args, names) {
  const options = {};
  const positional = [];
  for (let index = 0; index < args.length; index += 1) {
    const arg = args[index];
    if (names.includes(arg)) {
      index += 1;
      if (args[index] === undefined) throw new Error(`${arg} 뒤에 값이 필요하다`);
      options[arg] = args[index];
    } else if (arg.startsWith("-")) throw new Error(`모르는 옵션: ${arg}`);
    else positional.push(arg);
  }
  return { options, positional };
}

/** `이름=값` 줄로 만든다. 값에 줄바꿈이 있으면 출력 파일을 오염시키므로 거절한다. */
function outputLines(record) {
  return Object.entries(record)
    .map(([name, value]) => {
      const text = String(value);
      if (/[\r\n]/.test(text)) throw new Error(`출력 값에 줄바꿈이 있다: ${name}`);
      return `${name}=${text}\n`;
    })
    .join("");
}

function runTested(contract, io) {
  io.stdout(outputLines({ repo: contract.repo, tag: contract.testedTag }));
}

function runPlan(contract, io) {
  const plan = planWatch({ testedTag: contract.testedTag, lsRemoteOutput: io.readStdin() });
  io.stdout(outputLines({ repo: contract.repo, ...plan }));
}

function runIssue(positional, options, io) {
  const [resultPath, tag, outDir] = positional;
  if (!resultPath || !tag || !outDir) throw new Error("issue 에는 <검사 결과.json> <태그> <출력 디렉터리> 가 필요하다");
  const result = readJson(resultPath, "검사 결과 파일");
  if (typeof result.ok !== "boolean" || !Array.isArray(result.items)) {
    throw new Error(`검사 결과 형식이 아니다: ${resultPath}`);
  }
  const title = issueTitle(tag, result.ok);
  const body = renderIssueBody({ tag, result, runUrl: options["--run-url"] ?? null });
  fs.mkdirSync(outDir, { recursive: true });
  fs.writeFileSync(path.join(outDir, ISSUE_TITLE_FILE), `${title}\n`);
  fs.writeFileSync(path.join(outDir, ISSUE_BODY_FILE), body);
  io.stdout(outputLines({ title, ok: result.ok }));
}

/** 명령줄 진입점. io 는 { stdout, stderr, readStdin } 이다. 종료 코드를 돌려준다. */
export function main(args, io) {
  try {
    const [command, ...rest] = args;
    if (command === "--help" || command === "-h") {
      io.stdout(USAGE);
      return EXIT_OK;
    }
    if (command === undefined) throw new Error(`명령이 필요하다\n\n${USAGE}`);
    const { options, positional } = splitOptions(rest, ["--contract", "--run-url"]);
    const contractPath = options["--contract"] ?? DEFAULT_CONTRACT_PATH;
    if (command === "tested") runTested(loadContract(contractPath), io);
    else if (command === "plan") runPlan(loadContract(contractPath), io);
    else if (command === "issue") runIssue(positional, options, io);
    else throw new Error(`모르는 명령: ${command}`);
    return EXIT_OK;
  } catch (error) {
    io.stderr(`오류: ${error.message}\n`);
    return EXIT_ERROR;
  }
}

function isRunDirectly() {
  if (!process.argv[1]) return false;
  return import.meta.url === pathToFileURL(fs.realpathSync(path.resolve(process.argv[1]))).href;
}

if (isRunDirectly()) {
  process.exitCode = main(process.argv.slice(2), {
    stdout: (text) => process.stdout.write(text),
    stderr: (text) => process.stderr.write(text),
    readStdin: () => fs.readFileSync(0, "utf8"),
  });
}
