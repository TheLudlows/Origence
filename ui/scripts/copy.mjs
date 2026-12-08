import { cp, mkdir, readFile, readdir, rm, writeFile } from "node:fs/promises";
await rm("dist/public/client", { recursive: true, force: true });
await mkdir("dist/public", { recursive: true });
await cp("public", "dist/public", { recursive: true });
await mkdir("dist/public/client", { recursive: true });
for (const source of await readdir("src/client")) {
  if (!source.endsWith(".ts") || source.endsWith(".d.ts")) continue;
  const output = source.replace(/\.ts$/, ".js");
  await cp(`dist/client/${output}`, `dist/public/client/${output}`);
}

for (const [packageName, source, output, notice] of [
  ["marked", "lib/marked.esm.js", "marked-browser.js", "LICENSE"],
  ["dompurify", "dist/purify.es.mjs", "purify-browser.js", "LICENSE"],
]) {
  const license = await readFile("node_modules/" + packageName + "/" + notice, "utf8");
  const module = await readFile("node_modules/" + packageName + "/" + source, "utf8");
  await writeFile("dist/client/" + output, "/*!\n" + license.replaceAll("*/", "* /") + "\n*/\n" + module);
  await cp("dist/client/" + output, "dist/public/client/" + output);
}
