use super::{super::client, Result};
use futures_util::{SinkExt, StreamExt};
use serde_json::Value;
use std::time::Duration;
use tokio::{net::TcpStream, time::timeout};
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream, connect_async,
    tungstenite::{Error, Message, client::IntoClientRequest},
};

const LOST: &str = "Speech connection lost. Check your network and try again.";
const SLOW: &str = "Sarvam speech timed out. Try again.";
pub struct Socket(WebSocketStream<MaybeTlsStream<TcpStream>>);

impl Socket {
    pub async fn connect(path: &str, key: &str) -> Result<Self> {
        let mut request = format!("wss://api.sarvam.ai/{path}")
            .into_client_request()
            .map_err(|_| "Invalid speech settings.")?;
        request
            .headers_mut()
            .insert("api-subscription-key", client::subscription(key)?);
        let (socket, _) = timeout(Duration::from_secs(12), connect_async(request))
            .await
            .map_err(|_| SLOW)?
            .map_err(|err| match err {
                Error::Http(response) => client::message(response.status(), None),
                _ => LOST,
            })?;
        Ok(Self(socket))
    }

    pub async fn send(&mut self, frame: impl Into<Message>) -> Result<()> {
        timeout(Duration::from_secs(5), self.0.send(frame.into()))
            .await
            .map_err(|_| SLOW)?
            .map_err(|_| LOST)
    }

    pub async fn close(mut self) {
        // The server keeps the connection open after its final event.
        let _ = timeout(Duration::from_secs(1), self.0.close(None)).await;
    }

    pub async fn receive(&mut self) -> Result<Value> {
        loop {
            match self.0.next().await {
                Some(Ok(Message::Text(text))) => {
                    let event: Value =
                        serde_json::from_str(&text).map_err(|_| "Invalid speech response.")?;
                    if event["type"] == "error" || event["event"] == "error" {
                        return Err(
                            "Sarvam could not process speech. Check your language, access and credits.",
                        );
                    }
                    return Ok(event);
                }
                Some(Ok(Message::Ping(_) | Message::Pong(_))) => continue,
                _ => return Err(LOST),
            }
        }
    }
}
