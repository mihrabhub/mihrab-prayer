// Runs the README's TypeScript examples in order against a built package.
// Usage: node readme.test.cjs <path of the package's .js file> [<path of typescript's lib/tsc.js>: also checks the types]
const fs = require("fs"), path = require("path"), { execFileSync } = require("child_process");
const pkg = path.resolve(process.argv[2]), tsc = process.argv[3];
const blocks = [...fs.readFileSync(path.join(__dirname, "../README.md"), "utf8").matchAll(/```ts\r?\n([\s\S]*?)```/g)].map((m) => m[1]);
if (!blocks.length) throw new Error("no examples");
if (tsc) {
  const file = path.join(path.dirname(pkg), "readme.ts"), dts = "./" + path.basename(pkg);
  fs.writeFileSync(file, blocks.join("\n").replaceAll('"mihrab-prayer"', JSON.stringify(dts)));
  execFileSync(process.execPath, [tsc, "--noEmit", "--strict", "--target", "es2022", "--lib", "esnext,dom", "--module", "nodenext", "--moduleResolution", "nodenext", file], { stdio: "inherit" });
}
const js = blocks.join("\n")
  .replace(/import \{([^}]*)\} from "mihrab-prayer";/g, (_, names) => `const {${names.split(",").filter((n) => !/\btype\b/.test(n))}} = require(${JSON.stringify(pkg)});`)
  .replace(/^(const \w+): Rules =/gm, "$1 =").replace(/_ms!/g, "_ms");
new Function("require", js)(require);
console.log(`ok: ${blocks.length} README examples`);
