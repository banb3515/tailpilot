#!/usr/bin/env node
// upstream/contract.json 의 항목이 원본(TailRemote) 소스에 아직 있는지 검사한다.
// 사용법은 USAGE 를 본다. 검사 로직은 lib/contract-check.mjs 에 있다.

import fs from "node:fs";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { createCheckoutReader } from "./lib/checkout-reader.mjs";
import { checkContract, validateContract } from "./lib/contract-check.mjs";
import { formatReport } from "./lib/contract-report.mjs";

export const EXIT_OK = 0;
/** 원본이 계약에서 벗어났다. */
export const EXIT_DRIFT = 1;
/** 사용법이 틀렸거나 파일을 읽지 못했다. */
export const EXIT_USAGE = 2;

export const DEFAULT_CONTRACT_PATH = fileURLToPath(new URL("../upstream/contract.json", import.meta.url));

const USAGE = `사용법: node scripts/check-upstream-contract.mjs <원본 체크아웃 경로> [--json] [--contract <파일>]

  <원본 체크아웃 경로>  TailRemote 저장소를 받아 둔 디렉터리
  --json                보고서를 JSON 으로 출력한다 (오류일 때도 표준 출력은 JSON 이다)
  --contract <파일>     검사할 계약 파일 (기본: upstream/contract.json)
  --help                이 도움말

종료 코드: 0 모두 통과, 1 원본이 계약에서 벗어남, 2 사용법·입출력 오류
`;

const JSON_FLAG = "--json";

/** 사용법 오류. 메시지 뒤에 도움말을 붙여 보여 준다. */
class UsageError extends Error {}

/**
 * 검사를 돌리지 못했을 때 --json 으로 내보내는 객체.
 * kind 는 "usage"(인자가 틀림) 또는 "input"(계약 파일이나 체크아웃을 읽지 못함, 계약 형식이 틀림)이다.
 * 검사 결과와 달리 items 가 없으므로 받는 쪽이 결과로 착각하지 않는다.
 */
function errorReport(error) {
  return { ok: false, error: { kind: error instanceof UsageError ? "usage" : "input", message: error.message } };
}

function parseArgs(args) {
  const options = { checkout: null, json: false, help: false, contractPath: DEFAULT_CONTRACT_PATH };
  for (let index = 0; index < args.length; index += 1) {
    const arg = args[index];
    if (arg === JSON_FLAG) options.json = true;
    else if (arg === "--help" || arg === "-h") options.help = true;
    else if (arg === "--contract") {
      index += 1;
      if (args[index] === undefined) throw new UsageError("--contract 뒤에 파일 경로가 필요하다");
      options.contractPath = args[index];
    } else if (arg.startsWith("-")) throw new UsageError(`모르는 옵션: ${arg}`);
    else if (options.checkout !== null) throw new UsageError(`경로는 하나만 받는다: ${arg}`);
    else options.checkout = arg;
  }
  return options;
}

function loadContract(contractPath) {
  let text;
  try {
    text = fs.readFileSync(contractPath, "utf8");
  } catch (error) {
    throw new Error(`계약 파일을 읽지 못했다: ${contractPath} (${error.code ?? error.message})`);
  }
  let contract;
  try {
    contract = JSON.parse(text);
  } catch (error) {
    throw new Error(`계약 파일이 JSON 이 아니다: ${contractPath} (${error.message})`);
  }
  const problems = validateContract(contract);
  if (problems.length > 0) {
    throw new Error(`계약 파일 형식 오류: ${contractPath}\n${problems.map((line) => `  - ${line}`).join("\n")}`);
  }
  return contract;
}

function assertDirectory(checkout) {
  let stats;
  try {
    stats = fs.statSync(checkout);
  } catch (error) {
    throw new Error(`원본 체크아웃 디렉터리를 열지 못했다: ${checkout} (${error.code ?? error.message})`);
  }
  if (!stats.isDirectory()) throw new Error(`원본 체크아웃 경로가 디렉터리가 아니다: ${checkout}`);
}

function runCheck(options, io) {
  const contract = loadContract(options.contractPath);
  assertDirectory(options.checkout);
  const result = checkContract(contract, createCheckoutReader(options.checkout));
  io.stdout(options.json ? `${JSON.stringify(result, null, 2)}\n` : formatReport(result, { checkout: options.checkout }));
  return result.ok ? EXIT_OK : EXIT_DRIFT;
}

/** 명령줄 진입점. 종료 코드를 돌려준다. io.stdout / io.stderr 는 문자열을 받는 함수다. */
export function main(args, io) {
  try {
    const options = parseArgs(args);
    if (options.help) {
      io.stdout(USAGE);
      return EXIT_OK;
    }
    if (options.checkout === null) throw new UsageError("원본 체크아웃 경로가 필요하다");
    return runCheck(options, io);
  } catch (error) {
    io.stderr(`오류: ${error.message}\n`);
    if (error instanceof UsageError) io.stderr(`\n${USAGE}`);
    // 인자 해석이 끝나기 전에 실패했을 수도 있으므로 options 가 아니라 인자 목록을 본다.
    if (args.includes(JSON_FLAG)) io.stdout(`${JSON.stringify(errorReport(error), null, 2)}\n`);
    return EXIT_USAGE;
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
  });
}
