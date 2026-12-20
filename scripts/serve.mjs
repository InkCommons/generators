import http from "node:http";
import { readFile } from "node:fs/promises";
import { extname } from "node:path";
const types = {
  ".wasm": "application/wasm",
  ".js": "text/javascript",
  ".css": "text/css",
  ".html": "text/html",
  ".woff2": "font/woff2",
};
export async function serve(port = 0) {
  const server = http.createServer(async (req, res) => {
    const path = new URL(req.url, "http://localhost").pathname;
    if (!/^\/generators\/[\w.-]*$/.test(path)) return res.writeHead(404).end();
    const file = path.slice(12) || "index.html";
    try {
      const b = await readFile("dist/" + file);
      res
        .writeHead(200, {
          "Content-Type":
            (types[extname(file)] || "text/plain") +
            (file.endsWith(".html") ? "; charset=utf-8" : ""),
        })
        .end(b);
    } catch {
      res.writeHead(404).end();
    }
  });
  await new Promise((resolve) => server.listen(port, "127.0.0.1", resolve));
  return {
    server,
    url: "http://127.0.0.1:" + server.address().port + "/generators/",
  };
}
if (process.argv[1]?.endsWith("/serve.mjs"))
  console.log((await serve(8080)).url);
