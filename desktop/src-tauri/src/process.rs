//! Ejecución de los motores externos: stdin sin bloqueo, stderr acotado,
//! límite de tiempo y cancelación de todo el grupo de procesos.

use std::io;
use std::process::{ExitStatus, Stdio};
use std::time::Duration;

use nix::sys::signal::{Signal, killpg};
use nix::unistd::Pid;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdout, Command};
use tokio_util::sync::CancellationToken;

/// Solo se conserva el final de stderr, que es donde está el error.
const STDERR_TAIL: usize = 16 * 1024;
/// Margen entre SIGTERM y SIGKILL.
const GRACE: Duration = Duration::from_secs(2);

#[derive(Debug)]
pub struct Output {
    pub status: ExitStatus,
    pub stderr: String,
}

#[derive(Debug)]
pub enum RunError {
    Spawn(io::Error),
    Wait(io::Error),
    Timeout,
    Cancelled,
}

/// Mata el grupo si la espera se abandona antes de terminar.
struct Group(Option<Pid>);

impl Group {
    fn signal(&self, signal: Signal) {
        if let Some(pid) = self.0 {
            let _ = killpg(pid, signal);
        }
    }
}

impl Drop for Group {
    fn drop(&mut self) {
        self.signal(Signal::SIGKILL);
    }
}

type OnLine<'a> = &'a (dyn Fn(&str) + Send + Sync);

/// Ejecuta `command` con `input` por stdin. Al volver, en cualquier caso, no
/// queda vivo ningún proceso del grupo.
pub async fn run(
    command: Command,
    input: String,
    limit: Duration,
    cancel: &CancellationToken,
) -> Result<Output, RunError> {
    execute(command, input, limit, cancel, None).await
}

/// Como `run`, pero entrega cada línea de stdout según llega y mantiene stdin
/// abierto hasta el final: si la app muere de golpe, el proceso ve que se
/// cierra y puede terminar.
pub async fn run_watched(
    command: Command,
    input: String,
    limit: Duration,
    cancel: &CancellationToken,
    on_line: OnLine<'_>,
) -> Result<Output, RunError> {
    execute(command, input, limit, cancel, Some(on_line)).await
}

async fn read_lines(stdout: Option<ChildStdout>, on_line: Option<OnLine<'_>>) {
    if let (Some(stdout), Some(on_line)) = (stdout, on_line) {
        let mut lines = BufReader::new(stdout).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            on_line(&line);
        }
    }
}

async fn execute(
    mut command: Command,
    input: String,
    limit: Duration,
    cancel: &CancellationToken,
    on_line: Option<OnLine<'_>>,
) -> Result<Output, RunError> {
    if cancel.is_cancelled() {
        return Err(RunError::Cancelled);
    }
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(if on_line.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stderr(Stdio::piped())
        .process_group(0)
        .kill_on_drop(true)
        .spawn()
        .map_err(RunError::Spawn)?;
    let group = Group(child.id().map(|id| Pid::from_raw(id as i32)));

    let mut stdin = child.stdin.take().expect("stdin está redirigido");
    let hold = on_line.is_some();
    let writer = tokio::spawn(async move {
        // Si el proceso termina sin leerlo todo, manda su código de salida.
        let _ = stdin.write_all(input.as_bytes()).await;
        if hold {
            std::future::pending::<()>().await;
        }
    });

    let mut stderr = child.stderr.take().expect("stderr está redirigido");
    let mut reader = tokio::spawn(async move {
        let mut tail = Vec::new();
        let mut chunk = [0; 4096];
        while let Ok(read @ 1..) = stderr.read(&mut chunk).await {
            tail.extend_from_slice(&chunk[..read]);
            let excess = tail.len().saturating_sub(STDERR_TAIL);
            tail.drain(..excess);
        }
        String::from_utf8_lossy(&tail).into_owned()
    });

    let lines = read_lines(child.stdout.take(), on_line);
    tokio::pin!(lines);
    let deadline = tokio::time::sleep(limit);
    tokio::pin!(deadline);
    let mut reading = true;
    let result = loop {
        tokio::select! {
            status = child.wait() => break status.map_err(RunError::Wait),
            () = cancel.cancelled() => break Err(RunError::Cancelled),
            () = &mut deadline => break Err(RunError::Timeout),
            () = &mut lines, if reading => reading = false,
        }
    };
    if result.is_err() {
        terminate(&mut child, &group).await;
    }
    // Alcanza también a los nietos que el proceso haya dejado atrás; sin eso,
    // stderr podría seguir abierto y la lectura no acabaría.
    drop(group);
    writer.abort();
    // Las últimas líneas pueden seguir en la tubería, y ahí va el motivo del fallo.
    if reading {
        let _ = tokio::time::timeout(GRACE, &mut lines).await;
    }
    let stderr = match tokio::time::timeout(GRACE, &mut reader).await {
        Ok(text) => text.unwrap_or_default(),
        Err(_) => {
            reader.abort();
            String::new()
        }
    };
    result.map(|status| Output { status, stderr })
}

async fn terminate(child: &mut Child, group: &Group) {
    group.signal(Signal::SIGTERM);
    if tokio::time::timeout(GRACE, child.wait()).await.is_err() {
        group.signal(Signal::SIGKILL);
        let _ = child.wait().await;
    }
}
