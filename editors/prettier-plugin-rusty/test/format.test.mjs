import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import prettier from "prettier";
import * as rustyPlugin from "../index.js";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, "../../..");

test("formats fn, def, struct, and print cleanly and idempotently", async () => {
  const input = `
  py import math

struct   Point   {
x: int,
    y: int,
}

fn add(a: int, b: int) -> int {
return a + b   
}

async def main() {
      print("Sum:", add(2, 3))
if true {
print("inside")
} else {
print("other")
}
}
`;

  const expected = `py import math

struct   Point   {
    x: int,
    y: int,
}

fn add(a: int, b: int) -> int {
    return a + b
}

async def main() {
    print("Sum:", add(2, 3))
    if true {
        print("inside")
    } else {
        print("other")
    }
}
`;

  const formatted = await prettier.format(input, {
    filepath: "sample.rusty",
    plugins: [rustyPlugin],
  });
  assert.equal(formatted, expected);

  // Formatting must be idempotent
  const secondPass = await prettier.format(formatted, {
    filepath: "sample.rusty",
    plugins: [rustyPlugin],
  });
  assert.equal(secondPass, formatted);
});

test("preserves relative Python indentation inside py { ... } blocks", async () => {
  const input = `
async def start() {
py {
from fastapi import FastAPI
app = FastAPI()

@app.get("/health")
def health():
    return {"status": "ok"}
}
print("done")
}
`;

  const formatted = await prettier.format(input, {
    filepath: "service.rusty",
    plugins: [rustyPlugin],
  });

  assert.match(formatted, /    py \{\n        from fastapi import FastAPI/);
  assert.match(formatted, /        def health\(\):\n            return \{"status": "ok"\}\n    \}/);
});

test("formats all repository example .rusty files cleanly and idempotently", async () => {
  const examplesDir = path.join(repoRoot, "examples");
  const files = fs.readdirSync(examplesDir).filter((f) => f.endsWith(".rusty"));
  assert.ok(files.length >= 4);

  for (const file of files) {
    const content = fs.readFileSync(path.join(examplesDir, file), "utf8");
    const pass1 = await prettier.format(content, {
      filepath: file,
      plugins: [rustyPlugin],
    });
    const pass2 = await prettier.format(pass1, {
      filepath: file,
      plugins: [rustyPlugin],
    });
    assert.equal(pass2, pass1, `Formatting not idempotent for ${file}`);
  }
});

