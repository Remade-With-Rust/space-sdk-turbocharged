// SPDX-FileCopyrightText: Cloud Imperium Games
//
// SPDX-License-Identifier: LicenseRef-StarCitizen-Developer-Terms

use serde::Serialize;
use std::sync::{Arc, PoisonError};
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use tokio::sync::{Mutex, Notify};
use tokio_util::sync::CancellationToken;
use tonic::{Code, Status};

use sc_telemetry_client::{ContractLatch, Link, Passphrase};

use crate::proto::game_telemetry_service_client::GameTelemetryServiceClient;
use crate::catalog::Readings;
use crate::proto::{GameEvent, TelemetryStreamRequest, TelemetryStreamResponse, TriggerGameActionRequest};
use crate::types::{frame_json, JsRpcError, JsTriggerResult, JsTriggerableAction};

type TelemetryClient = GameTelemetryServiceClient<Link>;

fn telemetry_client(link: &Link) -> TelemetryClient {
    sc_telemetry_client::service_client(link)
}

fn parse_passphrase(pasted: &str) -> Result<Passphrase, String> {
    match Passphrase::parse(pasted) {
        Ok(Some(passphrase)) => Ok(passphrase),
        Ok(None) => Err("Enter the passphrase. Copy it from Options > Comms, FOIP, VR & Head Tracking in the game.".to_string()),
        Err(e) => Err(format!("Check the passphrase: {e}.")),
    }
}

/// Payload of telemetry-disconnected: why the telemetry stream ended.
#[derive(Clone, Serialize)]
struct JsStreamEnd {
    /// "closed", "error" or "unauthenticated".
    reason: &'static str,
    message: Option<String>,
}

impl JsStreamEnd {
    fn from_status(status: &Status) -> Self {
        let reason = if status.code() == Code::Unauthenticated { "unauthenticated" } else { "error" };
        Self { reason, message: Some(status.to_string()) }
    }
}

pub struct GrpcClient {
    cancel_token: CancellationToken,
    handle: Option<tokio::task::JoinHandle<()>>,
    link: Option<Link>, // None while disconnected
}

impl GrpcClient {
    pub fn new() -> Self {
        Self {
            cancel_token: CancellationToken::new(),
            handle: None,
            link: None,
        }
    }
}

pub type SharedGrpcClient = Arc<Mutex<GrpcClient>>;

/// Holds only the newest frame, as JSON. Don't push frames with `app.emit()`: it starves WebView2 rendering.
/// The page asks for each frame instead, and [`FrameSlot::next`] answers when there is one.
#[derive(Default)]
pub struct FrameSlot {
    frame: std::sync::Mutex<Option<String>>,
    arrived: Notify,
}

pub type LatestFrame = Arc<FrameSlot>;

impl FrameSlot {
    fn replace(&self, frame: Option<String>) -> Option<String> {
        // Every write replaces the whole frame, so a poisoned lock still holds a valid value.
        std::mem::replace(&mut *self.frame.lock().unwrap_or_else(PoisonError::into_inner), frame)
    }

    /// Stores a frame and wakes the page's request. If none waits, the next one returns at once.
    fn put(&self, frame: String) {
        self.replace(Some(frame));
        self.arrived.notify_one();
    }

    /// Removes the frame. Each frame reaches the page at most once.
    pub fn take(&self) -> Option<String> {
        self.replace(None)
    }

    /// Takes the newest frame, or waits for it. None after `patience` without one.
    pub async fn next(&self, patience: Duration) -> Option<String> {
        let frame = async {
            loop {
                if let Some(frame) = self.take() {
                    return frame;
                }
                self.arrived.notified().await;
            }
        };
        tokio::time::timeout(patience, frame).await.ok()
    }
}

/// Events happen once, but a frame that the page is too slow to take is replaced by the next one.
/// Its events move to that next frame, so that none is lost.
#[derive(Default)]
struct UntakenEvents(Vec<GameEvent>);

impl UntakenEvents {
    /// More than a page can be behind. Only a page that stopped asking gets here.
    const MAX: usize = 256;

    fn carry(&mut self, slot: &FrameSlot, frame: &mut TelemetryStreamResponse) {
        // Taking the old frame out first makes sure that the page can't get its events twice.
        if !self.0.is_empty() && slot.take().is_none() {
            self.0.clear();
        }
        if !self.0.is_empty() {
            let events = &mut frame.events.get_or_insert_default().events;
            events.splice(0..0, self.0.drain(..));
            events.drain(..events.len().saturating_sub(Self::MAX));
        }
        if let Some(events) = &frame.events {
            self.0.clone_from(&events.events);
        }
    }
}

async fn stop_stream(client: &mut GrpcClient) {
    client.cancel_token.cancel();
    if let Some(h) = client.handle.take() {
        let _ = h.await;
    }
}

/// Returns once TCP connects. A wrong passphrase arrives later as telemetry-disconnected, reason "unauthenticated".
pub async fn connect(
    app: AppHandle,
    client: &SharedGrpcClient,
    latest_frame: &LatestFrame,
    address: String,
    passphrase: String,
) -> Result<(), String> {
    let passphrase = parse_passphrase(&passphrase)?;

    let mut guard = client.lock().await;
    stop_stream(&mut guard).await;
    latest_frame.take();

    let token = CancellationToken::new();
    guard.cancel_token = token.clone();

    eprintln!("[grpc] Connecting to {}", address);
    let link = sc_telemetry_client::connect(&address, Some(&passphrase))
        .await
        .map_err(|e| format!("Connection failed: {}", e))?;

    let stream_client = telemetry_client(&link);
    guard.link = Some(link);

    // Don't await the stream open: on the main menu the game holds the headers until its first frame.
    let latest_frame = Arc::clone(latest_frame);
    let handle = tokio::spawn(stream_task(app, stream_client, token, address, latest_frame));

    guard.handle = Some(handle);
    eprintln!("[grpc] Socket up; stream task spawned, returning Ok");
    Ok(())
}

async fn stream_task(
    app: AppHandle,
    mut grpc_client: TelemetryClient,
    token: CancellationToken,
    address: String,
    latest_frame: LatestFrame,
) {
    // NOTE: WebView2 freezes if an emit arrives before the connect() result dispatches.
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;

    // Signal connected before the stream opens: a game on the main menu sends no frames.
    let _ = app.emit("telemetry-connected", &address);
    eprintln!("[grpc] Emitted telemetry-connected");

    eprintln!("[grpc] Opening telemetry stream");
    let mut stream = tokio::select! {
        _ = token.cancelled() => {
            eprintln!("[grpc] Cancelled before stream opened");
            return;
        }
        // Cancel-safe: dropping the pending stream-open RPC loses nothing.
        res = grpc_client.telemetry_stream(TelemetryStreamRequest {}) => match res {
            Ok(response) => response.into_inner(),
            Err(e) => {
                eprintln!("[grpc] Stream RPC failed: {}", e);
                let _ = app.emit("telemetry-disconnected", JsStreamEnd::from_status(&e));
                return;
            }
        }
    };

    let mut frame_count: u64 = 0;
    let mut capacity = 0;
    // One latch per stream, so that a reconnect starts without a contract.
    let mut contracts = ContractLatch::default();
    let mut readings = Readings::default();
    let mut untaken = UntakenEvents::default();

    loop {
        tokio::select! {
            _ = token.cancelled() => {
                eprintln!("[grpc] Stream cancelled");
                break;
            }
            // Cancel-safe: Streaming::message() keeps partial data in the stream, not in the future.
            msg = stream.message() => {
                match msg {
                    Ok(Some(mut frame)) => {
                        frame_count += 1;
                        contracts.absorb(&frame);
                        untaken.carry(&latest_frame, &mut frame);
                        let json = match frame_json(frame, contracts.current(), capacity, &mut readings) {
                            Ok(json) => json,
                            Err(e) => {
                                eprintln!("[grpc] Skipped frame {}: {}", frame_count, e);
                                continue;
                            }
                        };
                        // Frames differ little in length, so the next one rarely has to grow its buffer.
                        capacity = json.len() + 512;
                        latest_frame.put(json);

                        if frame_count <= 3 || frame_count.is_multiple_of(1000) {
                            eprintln!("[grpc] Stored frame {}", frame_count);
                        }
                    }
                    Ok(None) => {
                        eprintln!("[grpc] Stream ended (server closed)");
                        let _ = app.emit("telemetry-disconnected", JsStreamEnd { reason: "closed", message: None });
                        break;
                    }
                    Err(e) => {
                        eprintln!("[grpc] Stream error: {}", e);
                        let _ = app.emit("telemetry-disconnected", JsStreamEnd::from_status(&e));
                        break;
                    }
                }
            }
        }
    }
}

pub async fn disconnect(client: &SharedGrpcClient, latest_frame: &LatestFrame) {
    eprintln!("[grpc] Disconnecting");
    let mut guard = client.lock().await;
    stop_stream(&mut guard).await;
    guard.link = None;
    latest_frame.take();
    eprintln!("[grpc] Disconnected");
}

fn log_rpc_error(err: &JsRpcError) {
    eprintln!("[grpc] {}", err.to_log_line());
}

async fn active_link(client: &SharedGrpcClient, rpc: &str) -> Result<Link, JsRpcError> {
    // Callers must not hold the client lock across the RPC await, so this returns a link of its own.
    client.lock().await.link.clone().ok_or_else(|| {
        JsRpcError::local(rpc, "No active connection to the game client.")
    })
}

/// Triggers one press of an action. A non-OK game status is a result, not an error.
pub async fn trigger_game_action(
    client: &SharedGrpcClient,
    action_name: String,
) -> Result<JsTriggerResult, JsRpcError> {
    const RPC: &str = "TriggerGameAction";
    let link = active_link(client, RPC).await.inspect_err(log_rpc_error)?;
    // Not sc_telemetry_client::trigger_game_action: the viewer also shows the game's message.
    let mut grpc_client = telemetry_client(&link);
    let call = grpc_client.trigger_game_action(TriggerGameActionRequest { action_name, hold_ms: None });
    let response = sc_telemetry_client::with_rpc_timeout(call)
        .await
        .map_err(|e| JsRpcError::from_status(RPC, &e))
        .inspect_err(log_rpc_error)?;
    Ok(JsTriggerResult::from(response.into_inner()))
}

pub async fn list_triggerable_actions(
    client: &SharedGrpcClient,
) -> Result<Vec<JsTriggerableAction>, JsRpcError> {
    const RPC: &str = "ListTriggerableActions";
    let link = active_link(client, RPC).await.inspect_err(log_rpc_error)?;
    let actions = sc_telemetry_client::list_triggerable_actions(&link)
        .await
        .map_err(|e| JsRpcError::from_client_error(RPC, &e))
        .inspect_err(log_rpc_error)?;
    Ok(actions.into_iter().map(Into::into).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proto::EventsFrame;

    fn frame(events: &[i32]) -> TelemetryStreamResponse {
        let events = events.iter().map(|&r#type| GameEvent { r#type }).collect();
        TelemetryStreamResponse { events: Some(EventsFrame { events }), ..Default::default() }
    }

    fn types(frame: &TelemetryStreamResponse) -> Vec<i32> {
        frame.events.iter().flat_map(|e| &e.events).map(|e| e.r#type).collect()
    }

    #[tokio::test]
    async fn a_request_waits_for_the_next_frame() {
        let slot = LatestFrame::default();
        let waiting = tokio::spawn({
            let slot = Arc::clone(&slot);
            async move { slot.next(Duration::from_secs(20)).await }
        });
        tokio::time::sleep(Duration::from_millis(50)).await;
        slot.put("a".to_owned());
        assert_eq!(waiting.await.unwrap().as_deref(), Some("a"));
        assert_eq!(slot.next(Duration::from_millis(50)).await, None);
    }

    #[tokio::test]
    async fn a_frame_that_came_before_the_request_is_not_missed() {
        let slot = FrameSlot::default();
        slot.put("a".to_owned());
        slot.put("b".to_owned());
        assert_eq!(slot.next(Duration::ZERO).await.as_deref(), Some("b"));
        // The wake-up of "b" is still stored. It must not end the wait early.
        assert_eq!(slot.next(Duration::from_millis(50)).await, None);
    }

    #[test]
    fn events_of_a_frame_nobody_took_move_to_the_next_one() {
        let (slot, mut untaken) = (FrameSlot::default(), UntakenEvents::default());
        let mut step = |events: &[i32], page_takes: bool| {
            let mut frame = if events.is_empty() { TelemetryStreamResponse::default() } else { frame(events) };
            untaken.carry(&slot, &mut frame);
            slot.put(String::new());
            if page_takes {
                slot.take();
            }
            types(&frame)
        };
        assert_eq!(step(&[1], false), [1]);
        assert_eq!(step(&[], false), [1]);
        assert_eq!(step(&[2, 3], true), [1, 2, 3]);
        assert_eq!(step(&[], true), [0; 0]);
        assert_eq!(step(&[4], true), [4]);
        assert_eq!(step(&[4], true), [4]);
    }

    #[test]
    fn a_page_that_stopped_asking_keeps_only_the_newest_events() {
        let (slot, mut untaken) = (FrameSlot::default(), UntakenEvents::default());
        for i in 0..1000 {
            untaken.carry(&slot, &mut frame(&[i]));
            slot.put(String::new());
        }
        assert_eq!(untaken.0.len(), UntakenEvents::MAX);
        assert_eq!(untaken.0.last().unwrap().r#type, 999);
    }
}
