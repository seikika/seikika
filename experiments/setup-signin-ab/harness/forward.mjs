// forward.mjs LISTENHOST:PORT TARGETHOST:PORT   hands every connection on to the target
import net from "node:net";

const [listen, target] = process.argv.slice(2).map((address) => address.split(":"));
const server = net.createServer((from) => {
  const to = net.connect(Number(target[1]), target[0]);
  from.pipe(to).pipe(from);
  // Whichever side ends, both sockets go. Otherwise each leaves a file descriptor open.
  for (const [one, other] of [[from, to], [to, from]]) {
    one.on("error", () => other.destroy());
    one.on("close", () => other.destroy());
  }
});
server.listen(Number(listen[1]), listen[0]);
