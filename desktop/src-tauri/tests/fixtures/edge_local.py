"""CLI real de edge-tts contra un servidor simulado en 127.0.0.1.

Solo cambia la dirección del servicio: argumentos, stdin, protocolo y errores
son los de edge-tts. Se ejecuta con el Python del entorno de edge-tts.

EDGE_LOCAL_MODE: ok | 403 | sin-audio | cortar
EDGE_LOCAL_MP3:  audio que devuelve el servidor
EDGE_LOCAL_SSML: archivo donde anotar el SSML recibido
"""

import asyncio
import os
from pathlib import Path

import edge_tts.communicate
from aiohttp import web
from edge_tts.util import amain

MODE = os.environ.get("EDGE_LOCAL_MODE", "ok")


async def serve(request: web.Request) -> web.StreamResponse:
    if MODE == "403":
        return web.Response(status=403)
    socket = web.WebSocketResponse()
    await socket.prepare(request)
    await socket.receive_str()
    ssml = await socket.receive_str()
    if log := os.environ.get("EDGE_LOCAL_SSML"):
        with open(log, "a", encoding="utf-8") as file:
            file.write(ssml + "\n")
    if MODE == "cortar":
        request.transport.abort()
        return socket
    await socket.send_str("Path:turn.start\r\n\r\n{}")
    if MODE == "ok":
        header = b"X-RequestId:local\r\nContent-Type:audio/mpeg\r\nPath:audio\r\n"
        audio = Path(os.environ["EDGE_LOCAL_MP3"]).read_bytes()
        for start in range(0, len(audio), 4096):
            chunk = audio[start : start + 4096]
            await socket.send_bytes(len(header).to_bytes(2, "big") + header + chunk)
    await socket.send_str("Path:turn.end\r\n\r\n{}")
    return socket


async def main() -> None:
    app = web.Application()
    app.router.add_get("/edge", serve)
    runner = web.AppRunner(app)
    await runner.setup()
    site = web.TCPSite(runner, "127.0.0.1", 0)
    await site.start()
    port = runner.addresses[0][1]
    edge_tts.communicate.WSS_URL = f"ws://127.0.0.1:{port}/edge?local=1"
    await amain()


asyncio.run(main())
