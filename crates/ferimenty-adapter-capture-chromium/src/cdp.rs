//! Cliente mínimo del Protocolo DevTools: HTTP `/json` + WebSocket (RFC 6455) sobre TCP local.

use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

pub type CdpResult<T> = Result<T, String>;

/// GET sencillo (HTTP/1.1, `Connection: close`); devuelve el cuerpo.
pub async fn http_get(port: u16, path: &str) -> CdpResult<String> {
    let mut s = TcpStream::connect(("127.0.0.1", port))
        .await
        .map_err(|e| e.to_string())?;
    let req = format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n");
    s.write_all(req.as_bytes())
        .await
        .map_err(|e| e.to_string())?;
    // El servidor DevTools no siempre cierra la conexión: se lee por Content-Length.
    let mut head = Vec::new();
    let mut b = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        s.read_exact(&mut b).await.map_err(|e| e.to_string())?;
        head.push(b[0]);
        if head.len() > 16384 {
            return Err("cabecera HTTP demasiado larga".into());
        }
    }
    let head = String::from_utf8_lossy(&head).to_ascii_lowercase();
    let len: usize = head
        .lines()
        .find_map(|l| l.strip_prefix("content-length:"))
        .and_then(|v| v.trim().parse().ok())
        .ok_or_else(|| "respuesta HTTP sin Content-Length".to_string())?;
    let mut body = vec![0u8; len];
    s.read_exact(&mut body).await.map_err(|e| e.to_string())?;
    Ok(String::from_utf8_lossy(&body).into_owned())
}

pub struct Ws {
    stream: TcpStream,
    next_id: u64,
    /// Eventos recibidos mientras se esperaba una respuesta.
    pub events: Vec<Value>,
}

impl Ws {
    pub async fn connect(port: u16, path: &str) -> CdpResult<Ws> {
        let mut stream = TcpStream::connect(("127.0.0.1", port))
            .await
            .map_err(|e| e.to_string())?;
        let req = format!(
            "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nUpgrade: websocket\r\n\
             Connection: Upgrade\r\nSec-WebSocket-Key: ZmVyaW1lbnR5LWNhcHR1cmU=\r\n\
             Sec-WebSocket-Version: 13\r\n\r\n"
        );
        stream
            .write_all(req.as_bytes())
            .await
            .map_err(|e| e.to_string())?;
        // Cabecera de respuesta hasta CRLFCRLF (byte a byte: nada de datos WS se pierde).
        let mut head = Vec::new();
        let mut b = [0u8; 1];
        while !head.ends_with(b"\r\n\r\n") {
            stream.read_exact(&mut b).await.map_err(|e| e.to_string())?;
            head.push(b[0]);
            if head.len() > 8192 {
                return Err("cabecera WS demasiado larga".into());
            }
        }
        if !String::from_utf8_lossy(&head).contains(" 101 ") {
            return Err(format!(
                "handshake WS rechazado: {}",
                String::from_utf8_lossy(&head).lines().next().unwrap_or("")
            ));
        }
        Ok(Ws {
            stream,
            next_id: 0,
            events: Vec::new(),
        })
    }

    async fn write_frame(&mut self, opcode: u8, payload: &[u8]) -> CdpResult<()> {
        let mut f = vec![0x80 | opcode];
        let n = payload.len();
        if n < 126 {
            f.push(0x80 | n as u8);
        } else if n <= 0xFFFF {
            f.push(0x80 | 126);
            f.extend_from_slice(&(n as u16).to_be_bytes());
        } else {
            f.push(0x80 | 127);
            f.extend_from_slice(&(n as u64).to_be_bytes());
        }
        // Máscara obligatoria en el cliente; con servidor local basta una clave fija.
        let key = [0x1f, 0x2e, 0x3d, 0x4c];
        f.extend_from_slice(&key);
        f.extend(payload.iter().enumerate().map(|(i, b)| b ^ key[i % 4]));
        self.stream.write_all(&f).await.map_err(|e| e.to_string())
    }

    /// Siguiente mensaje de texto completo (responde ping, ignora el resto).
    async fn read_message(&mut self) -> CdpResult<String> {
        let mut msg: Vec<u8> = Vec::new();
        loop {
            let mut h = [0u8; 2];
            self.stream
                .read_exact(&mut h)
                .await
                .map_err(|e| e.to_string())?;
            let (fin, opcode) = (h[0] & 0x80 != 0, h[0] & 0x0f);
            let mut len = (h[1] & 0x7f) as u64;
            if len == 126 {
                let mut b = [0u8; 2];
                self.stream
                    .read_exact(&mut b)
                    .await
                    .map_err(|e| e.to_string())?;
                len = u16::from_be_bytes(b) as u64;
            } else if len == 127 {
                let mut b = [0u8; 8];
                self.stream
                    .read_exact(&mut b)
                    .await
                    .map_err(|e| e.to_string())?;
                len = u64::from_be_bytes(b);
            }
            if len > 256 * 1024 * 1024 {
                return Err("mensaje WS demasiado grande".into());
            }
            let mut payload = vec![0u8; len as usize];
            self.stream
                .read_exact(&mut payload)
                .await
                .map_err(|e| e.to_string())?;
            match opcode {
                0x0..=0x2 => {
                    msg.extend_from_slice(&payload);
                    if fin {
                        return String::from_utf8(msg).map_err(|e| e.to_string());
                    }
                }
                0x8 => return Err("el navegador cerró el WebSocket".into()),
                0x9 => self.write_frame(0xA, &payload).await?,
                _ => {}
            }
        }
    }

    /// Envía un comando y espera su respuesta; los eventos se acumulan en `events`.
    pub async fn call(&mut self, method: &str, params: Value) -> CdpResult<Value> {
        self.next_id += 1;
        let id = self.next_id;
        let body = json!({"id": id, "method": method, "params": params}).to_string();
        self.write_frame(0x1, body.as_bytes()).await?;
        loop {
            let m: Value =
                serde_json::from_str(&self.read_message().await?).map_err(|e| e.to_string())?;
            if m.get("id").and_then(Value::as_u64) == Some(id) {
                if let Some(e) = m.get("error") {
                    return Err(format!("{method}: {e}"));
                }
                return Ok(m.get("result").cloned().unwrap_or(Value::Null));
            }
            if m.get("method").is_some() {
                self.events.push(m);
            }
        }
    }

    /// Espera un evento por nombre (mira primero los ya recibidos).
    pub async fn wait_event(&mut self, method: &str) -> CdpResult<Value> {
        loop {
            if let Some(i) = self
                .events
                .iter()
                .position(|e| e.get("method").and_then(Value::as_str) == Some(method))
            {
                return Ok(self.events.remove(i));
            }
            let m: Value =
                serde_json::from_str(&self.read_message().await?).map_err(|e| e.to_string())?;
            if m.get("method").is_some() {
                self.events.push(m);
            }
        }
    }
}

pub fn base64_decode(s: &str) -> CdpResult<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' | b'\n' | b'\r' => continue,
            _ => return Err(format!("base64 inválido: {c}")),
        };
        acc = (acc << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::base64_decode;

    #[test]
    fn base64() {
        assert_eq!(base64_decode("aG9sYQ==").unwrap(), b"hola");
        assert_eq!(base64_decode("aG9sYSE=").unwrap(), b"hola!");
        assert_eq!(base64_decode("").unwrap(), b"");
    }
}
