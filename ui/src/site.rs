// Copyright (C) 2026 dekajoule
// SPDX-License-Identifier: GPL-2.0-or-later

//! What the web remote answers from the screen (ADR 0049, the command layer, beside `cmd` and `scpi`): its state, the
//! last record as a file, an update package, a waveform file for a reference slot, the live picture, and MCP (its
//! tools in site/mcp.rs). The transport is `oos_remote::http` (ADR 0064): it reads the requests, keeps the limits and
//! sends the answers, and asks the screen through `oos_remote::http::Site`, which `Ctx` is for one pass of the frame
//! loop.

use crate::gfx::Canvas;
use crate::scpi::Scpi;
use crate::shots::{snapshot, Live};
use crate::ui::Ui;
use oos_remote::http::Body;
use oos_system::net::SenderGroup;
use oos_system::replies::Link;
use std::net::TcpStream;
use std::sync::Arc;

/// What an answer of the web server may use: the screen, its last picture, the SCPI interpreter and the live picture,
/// for one pass of the frame loop.
pub struct Ctx<'a> {
    ui: &'a mut Ui,
    cv: &'a Canvas,
    scpi: &'a mut Scpi,
    live: Option<&'a Live>,
    #[cfg(any(target_os = "linux", test))]
    panel: Option<&'a crate::shots::panel::Panel>,
}

impl<'a> Ctx<'a> {
    pub fn new(ui: &'a mut Ui, cv: &'a Canvas, scpi: &'a mut Scpi) -> Ctx<'a> {
        Ctx {
            ui,
            cv,
            scpi,
            live: None,
            #[cfg(any(target_os = "linux", test))]
            panel: None,
        }
    }

    /// With the live picture of the frame loop: without it `/screen.png` and `/screen.jpg` are answered 503 (tests
    /// that ask for no picture).
    pub fn with_live(mut self, live: &'a Live) -> Ctx<'a> {
        self.live = Some(live);
        self
    }

    /// Device screenshots take their pixels from the next eligible panel submission.
    #[cfg(any(target_os = "linux", test))]
    pub fn with_panel(mut self, live: &'a Live) -> Self {
        self.panel = Some(&live.panel);
        self.with_live(live)
    }
}

/// The waveform files `POST /waveform` takes, read on the web server's thread: the traces of one, and what of it was
/// not read (`store::parse_wave_noted`).
pub type Upload = (Vec<crate::store::WaveTrace>, String);

/// The web server of oos-ui: the transport of oos-remote with the screen's uploads.
pub type Web = oos_remote::http::Http<Upload>;

impl oos_remote::http::Site for Ctx<'_> {
    type Upload = Upload;
    const MAX_WAVEFORM: usize = crate::store::MAX_WAVEFORM_BYTES;

    /// The live picture's turn (`Live::tick`).
    fn pass(&mut self) {
        if let Some(live) = self.live {
            live.tick(self.cv);
            // Remote services > VNC: the port for desktop viewers follows its switch
            live.vnc.serve(self.ui.sys.remote_vnc.then(crate::vnc::configured_port));
        }
        mcp::expire_files(self.scpi);
    }

    /// The live picture answers it; 503 without one (tests that ask for no picture).
    fn picture(&mut self, s: &TcpStream, link: &Link, have: Option<String>, jpeg: bool, senders: &Arc<SenderGroup>) {
        match self.live {
            Some(live) => live.request(s, link, have, self.cv, jpeg, senders),
            None => crate::net::busy_answer(s, "no live picture"),
        }
    }

    /// The pointer of the VNC viewers, as text commands (`vnc.rs`).
    fn commands(&mut self) -> Vec<String> {
        self.live.map(|l| l.vnc.take_cmds()).unwrap_or_default()
    }

    /// noVNC as it lies in the program (gzip, which every browser takes), and the VNC page's WebSocket: from there on a
    /// viewer's thread has the connection (`vnc.rs`).
    fn take(
        &mut self,
        route: &str,
        head: &str,
        rest: &[u8],
        s: &TcpStream,
        link: &Link,
        senders: &Arc<SenderGroup>,
    ) -> bool {
        let header = |name: &str| {
            head.lines().skip(1).find_map(|l| {
                let (k, v) = l.split_once(':')?;
                k.trim().eq_ignore_ascii_case(name).then(|| v.trim())
            })
        };
        let Some(live) = self.live else { return false };
        match route {
            "/novnc.js" => {
                let gz = crate::vnc::NOVNC_GZ;
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/javascript\r\nContent-Encoding: gzip\r\nContent-Length: {}\r\nCache-Control: max-age=3600\r\nConnection: close\r\n\r\n",
                    gz.len()
                );
                // its room in the reply budget of the remote transports (ADR 0107) until it is sent
                match link.reserve(head.len() + gz.len()) {
                    Ok(reply) => {
                        if !crate::net::send_in_background(s, senders, head, gz, reply) {
                            crate::net::busy_answer(s, "both sender threads busy");
                        }
                    }
                    Err(_) => crate::net::busy_answer(s, "no room in the reply budget for /novnc.js"),
                }
                true
            }
            "/websockify" if header("upgrade").is_some_and(|u| u.eq_ignore_ascii_case("websocket")) => {
                let binary = header("sec-websocket-protocol").is_some_and(|p| p.split(',').any(|p| p.trim() == "binary"));
                let size = (self.cv.w as usize, self.cv.h as usize);
                let adopted = match (header("sec-websocket-key"), s.try_clone()) {
                    (Some(key), Ok(c)) => live.vnc.adopt(c, key, binary, rest, size),
                    _ => false,
                };
                if !adopted {
                    crate::net::busy_answer(s, "no VNC viewer taken");
                }
                true
            }
            _ => false,
        }
    }

    /// Keys, knobs and taps (`cmd::remote_ok`).
    fn remote_ok(&self, line: &str) -> bool {
        crate::cmd::remote_ok(line)
    }

    /// /ui-state, /stamp, /wave.csv, /la.csv, /wave.bin, POST /update, /screen.bmp, /files, /files/<file>, /mcp and
    /// /mcp/waveform/<file>.
    fn answer(&mut self, route: &str, post: bool, body: &[u8]) -> Option<(&'static str, Body, bool)> {
        let ok = |ctype: &'static str, b: Vec<u8>| Some((ctype, Body::Now(b), false));
        let file = |ctype: &'static str, r: Result<Vec<u8>, String>| match r {
            Ok(b) => Some((ctype, Body::Now(b), false)),
            Err(e) => Some(("text/plain", Body::Now(e.into_bytes()), true)),
        };
        let ui = &mut *self.ui;
        match route {
            "/ui-state" if !post => ok("application/json", ui.workflow_state().into_bytes()),
            // the screen through noVNC (`vnc.rs`)
            "/vnc" if !post => ok("text/html; charset=utf-8", crate::vnc::PAGE.as_bytes().to_vec()),
            // the scope's local time for the names of the page's downloads; empty while its clock is not set
            "/stamp" => ok("text/plain", ui.file_stamp().unwrap_or_default().into_bytes()),
            "/wave.csv" => file("text/csv; charset=utf-8", ui.web_wave_csv().map(String::into_bytes)),
            "/la.csv" => file("text/csv; charset=utf-8", ui.web_la_csv().map(String::into_bytes)),
            "/wave.bin" => file("application/octet-stream", ui.web_wave_bin()),
            "/update" if post => match ui.update_upload(body) {
                Ok(m) => ok("text/plain", m.into_bytes()),
                // refused: the body says why (409, #205)
                Err(e) => Some(("text/plain", Body::Now(format!("REFUSED: {}", e).into_bytes()), true)),
            },
            // what a monitor on the HDMI port gets: the frame loop copies its next picture for this request and a thread
            // encodes it; the sender thread waits for it. 409 while no monitor is driven
            "/monitor.png" if !post => match (self.live, ui.hdmi.out) {
                (Some(live), Some((w, h))) => {
                    let (monitor, since) = (std::sync::Arc::clone(&live.monitor), live.monitor.ask());
                    let make = move || {
                        monitor.wait(since, crate::shots::MONITOR_WAIT).map(|png| png.to_vec()).unwrap_or_default()
                    };
                    // a PNG of the monitor's picture is below its pixels' 4 bytes each
                    let most = w as usize * h as usize * 4 + 1024;
                    Some(("image/png", Body::Later { most, make: Box::new(make) }, false))
                }
                _ => Some(("text/plain", Body::Now(b"No monitor is connected".to_vec()), true)),
            },
            // the screen copied here, encoded on a sender thread
            "/screen.bmp" => {
                let shot = snapshot(self.cv);
                let most = crate::scpi::bmp_len(&shot);
                Some(("image/bmp", Body::Later { most, make: Box::new(move || crate::scpi::bmp(&shot)) }, false))
            }
            // the files the scope saved, read only (oos-plus)
            "/files" if !post => ok("application/json", files::list(&ui.save_dir()).into_bytes()),
            _ if !post && route.starts_with("/files/") => {
                Some(files::download(&ui.save_dir(), &route["/files/".len()..]))
            }
            _ if !post && route.starts_with("/mcp/waveform/") => {
                let name = &route["/mcp/waveform/".len()..];
                file("text/csv; charset=utf-8", waveform_csv(ui, self.scpi, name))
            }
            // the problem report (ADR 0120, docs/report.md): gathered here (`recent`: at most once a second), its
            // screenshot encoded and the tar packed on a sender thread. The picture is the canvas as last drawn, or read
            // back from the GPU, not one drawn for a report (whose top bar hides the address), and maybe of a state
            // before the screen's now: left out, with a note, when that picture or the screen now shows what
            // identifies the unit or the address in the top bar
            "/report.tar" => {
                let shown = ui.shown().or(ui.reports.canvas);
                let shot = (!shown.identity && !shown.addr).then(|| snapshot(self.cv));
                let mut r = crate::cmd::report::recent(ui, std::time::Instant::now());
                if shown.identity {
                    r.note(crate::cmd::report::NO_PICTURE_IDENTITY);
                } else if shown.addr {
                    r.note("screenshot omitted: the top bar may show the address (System > Network > Show address)");
                }
                let make = move || {
                    if let Some(s) = shot {
                        r.png(crate::store::png_of(&s));
                    }
                    r.bundle("oos-report").bytes
                };
                Some(("application/x-tar", Body::Later { most: crate::report::MAX_BYTES, make: Box::new(make) }, false))
            }
            "/mcp" => match mcp(&String::from_utf8_lossy(body), self) {
                Some(b) => Some(("application/json", b, false)),
                None => ok("", Vec::new()),
            },
            _ => None,
        }
    }

    /// `Ui::update_status` (run by the server on a thread of its own), and the result of the last upload.
    fn update_state(&mut self) -> (fn() -> String, String) {
        (Ui::update_status, self.ui.update_last().to_string())
    }

    /// `Ui::waveform_epoch`.
    fn waveform_epoch(&self) -> u64 {
        self.ui.waveform_epoch()
    }

    fn parse_upload(file: &[u8], name: &str) -> Result<Upload, String> {
        crate::store::parse_wave_noted(file, name)
    }

    fn take_upload(&mut self, parsed: Result<Upload, String>, name: &str, slot: usize, epoch: u64) -> (bool, String) {
        let ui = &mut *self.ui;
        let previous = ui.ref_slot();
        let result = if ui.waveform_epoch() != epoch {
            Err("The session changed while the file was read; load it again.".to_string())
        } else {
            parsed.and_then(|(traces, left_out)| ui.commit_waveform_traces_at(traces, name, slot).map(|()| left_out))
        };
        match result {
            Ok(left_out) => {
                ui.toast_left_out(&left_out);
                let hint = if ui.record_mode() {
                    "Use Run/Stop or Single to acquire from this record; Return to live restores the live source."
                } else {
                    "It is on with the live channels. Fit shows its full record; Take over enters stored acquisition."
                };
                let left_out = if left_out.is_empty() { String::new() } else { format!(" ({left_out})") };
                (true, format!("Loaded {} into R{}{}. {}", name, ui.ref_slot() + 1, left_out, hint))
            }
            Err(error) => {
                ui.ref_slot_set(previous);
                (false, error)
            }
        }
    }
}

mod files;
mod mcp;
pub use mcp::{mcp, waveform_csv};

#[cfg(test)]
mod tests;
