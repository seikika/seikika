// forward.mjs LISTENHOST:PORT TARGETHOST:PORT
import net from "node:net"; const [l, t] = process.argv.slice(2).map((s) => s.split(":"));
net.createServer((a) => { const b = net.connect(+t[1], t[0]); a.pipe(b).pipe(a); a.on("error", () => b.destroy()); b.on("error", () => a.destroy()); }).listen(+l[1], l[0]);
