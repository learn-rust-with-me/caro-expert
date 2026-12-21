use crate::{Result, frame::Frame, require};
use std::{
    collections::BTreeSet,
    fs,
    path::Path,
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};
use x11rb::{
    connection::Connection,
    protocol::{
        xproto::{self, ConfigureWindowAux, ConnectionExt, ImageFormat, MapState, Window},
        xtest,
    },
    rust_connection::RustConnection,
};

#[derive(Clone, Copy)]
pub struct Rect(pub i16, pub i16, pub u16, pub u16);

pub fn wait<T>(
    label: &str,
    seconds: u64,
    mut action: impl FnMut() -> Result<Option<T>>,
) -> Result<T> {
    let deadline = Instant::now() + Duration::from_secs(seconds);
    while Instant::now() < deadline {
        if let Some(value) = action()? {
            return Ok(value);
        }
        thread::sleep(Duration::from_millis(3));
    }
    Err(format!("timeout: {label}").into())
}

pub fn until(label: &str, seconds: u64, mut action: impl FnMut() -> Result<bool>) -> Result<()> {
    wait(label, seconds, || Ok(action()?.then_some(())))
}

pub struct Display {
    conn: RustConnection,
    root: Window,
}

pub struct App<'a> {
    display: &'a Display,
    pub window: Window,
    child: Child,
}

impl Display {
    pub fn connect() -> Result<Self> {
        let (conn, screen) = x11rb::connect(None)?;
        let root = conn.setup().roots[screen].root;
        Ok(Self { conn, root })
    }

    fn windows(&self) -> Result<Vec<Window>> {
        Ok(self.conn.query_tree(self.root)?.reply()?.children)
    }

    pub fn app(&self, binary: &Path, prefix: &Path) -> Result<App<'_>> {
        self.launch(
            binary,
            &prefix.with_extension("stderr.txt"),
            Some(&prefix.with_extension("stdout.txt")),
            None,
        )
    }

    pub fn launch(
        &self,
        binary: &Path,
        stderr: &Path,
        stdout: Option<&Path>,
        strips: Option<&Path>,
    ) -> Result<App<'_>> {
        let before: BTreeSet<_> = self.windows()?.into_iter().collect();
        let mut command = Command::new(binary.canonicalize()?);
        if let Some(path) = strips {
            command.env("P011_STRIPS", path);
        }
        let child = command
            .env("WINIT_UNIX_BACKEND", "x11")
            .env("WINIT_X11_SCALE_FACTOR", "1")
            .env_remove("WAYLAND_DISPLAY")
            .stdout(match stdout {
                Some(p) => Stdio::from(fs::File::create(p)?),
                None => Stdio::null(),
            })
            .stderr(Stdio::from(fs::File::create(stderr)?))
            .spawn()?;
        let mut app = App {
            display: self,
            window: 0,
            child,
        };
        app.window = wait("mapped app window", 20, || {
            if let Some(status) = app.child.try_wait()? {
                let log = fs::read(stderr)?;
                let tail = String::from_utf8_lossy(&log[log.len().saturating_sub(4000)..]);
                return Err(format!("app exited before window mapped ({status}): {tail}").into());
            }
            for window in self.windows()? {
                if before.contains(&window) {
                    continue;
                }
                // A transient unmapped X11 window may disappear between the two queries.
                let info = self.conn.get_geometry(window)?.reply();
                if !info.is_ok_and(|bounds| bounds.width >= 500 && bounds.height >= 400) {
                    continue;
                }
                if self
                    .conn
                    .get_window_attributes(window)?
                    .reply()
                    .is_ok_and(|attr| attr.map_state == MapState::VIEWABLE)
                {
                    return Ok(Some(window));
                }
            }
            Ok(None)
        })?;
        Ok(app)
    }
}

impl App<'_> {
    pub fn pid(&self) -> u32 {
        self.child.id()
    }
    pub fn focus(&self) -> Result<()> {
        self.display
            .conn
            .set_input_focus(xproto::InputFocus::PARENT, self.window, x11rb::CURRENT_TIME)?
            .check()?;
        Ok(())
    }
    pub fn key(&self, symbol: u32) -> Result<()> {
        let conn = &self.display.conn;
        let setup = conn.setup();
        let first = setup.min_keycode;
        let map = conn
            .get_keyboard_mapping(first, setup.max_keycode - first + 1)?
            .reply()?;
        let index = map
            .keysyms
            .chunks_exact(map.keysyms_per_keycode.into())
            .position(|group| group.first() == Some(&symbol))
            .ok_or("unmapped key")?;
        let code = first + u8::try_from(index)?;
        let press = xtest::fake_input(conn, xproto::KEY_PRESS_EVENT, code, 0, 0, 0, 0, 0)?;
        let release = xtest::fake_input(conn, xproto::KEY_RELEASE_EVENT, code, 0, 0, 0, 0, 0)?;
        press.check()?;
        release.check()?;
        Ok(())
    }
    pub fn size(&self) -> Result<(u16, u16)> {
        let bounds = self.display.conn.get_geometry(self.window)?.reply()?;
        Ok((bounds.width, bounds.height))
    }

    pub fn resize(&self, w: u16, h: u16) -> Result<()> {
        self.display
            .conn
            .configure_window(
                self.window,
                &ConfigureWindowAux::new()
                    .x(20)
                    .y(20)
                    .width(u32::from(w))
                    .height(u32::from(h)),
            )?
            .check()?;
        until("resize", 8, || Ok(self.size()? == (w, h)))
    }

    pub fn pixels(&self, region: Option<Rect>) -> Result<Frame> {
        let Rect(x, y, w, h) = match region {
            Some(rect) => rect,
            None => {
                let (w, h) = self.size()?;
                Rect(0, 0, w, h)
            }
        };
        let image = self
            .display
            .conn
            .get_image(ImageFormat::Z_PIXMAP, self.window, x, y, w, h, u32::MAX)?
            .reply()?;
        require(
            image.depth == 24 && image.data.len() == usize::from(w) * usize::from(h) * 4,
            "unexpected X11 pixel format",
        )?;
        let pixels = image
            .data
            .chunks_exact(4)
            .map(|b| [b[2], b[1], b[0]])
            .collect();
        Ok(Frame {
            width: w.into(),
            height: h.into(),
            pixels,
        })
    }

    pub fn pointer(&self, x: i16, y: i16) -> Result<()> {
        let conn = &self.display.conn;
        let root = self.display.root;
        let position = conn
            .translate_coordinates(self.window, root, 0, 0)?
            .reply()?;
        xtest::fake_input(
            conn,
            xproto::MOTION_NOTIFY_EVENT,
            0,
            0,
            root,
            position.dst_x + x,
            position.dst_y + y,
            0,
        )?
        .check()?;
        Ok(())
    }

    pub fn button(&self, detail: u8, press: bool) -> Result<()> {
        let kind = if press {
            xproto::BUTTON_PRESS_EVENT
        } else {
            xproto::BUTTON_RELEASE_EVENT
        };
        xtest::fake_input(&self.display.conn, kind, detail, 0, 0, 0, 0, 0)?.check()?;
        Ok(())
    }

    pub fn tap(&self, detail: u8) -> Result<()> {
        let conn = &self.display.conn;
        let press = xtest::fake_input(conn, xproto::BUTTON_PRESS_EVENT, detail, 0, 0, 0, 0, 0)?;
        let release = xtest::fake_input(conn, xproto::BUTTON_RELEASE_EVENT, detail, 0, 0, 0, 0, 0)?;
        press.check()?;
        release.check()?;
        Ok(())
    }

    pub fn click(&self, x: i16, y: i16) -> Result<()> {
        self.pointer(x, y)?;
        thread::sleep(Duration::from_millis(40));
        self.button(1, true)?;
        thread::sleep(Duration::from_millis(20));
        self.button(1, false)?;
        thread::sleep(Duration::from_millis(80));
        Ok(())
    }
}

impl Drop for App<'_> {
    fn drop(&mut self) {
        if self.child.try_wait().ok().flatten().is_none() {
            #[cfg(unix)]
            let _ = Command::new("kill")
                .args(["-TERM", &self.child.id().to_string()])
                .status();
            let _ = until("terminate app", 5, || Ok(self.child.try_wait()?.is_some()));
            if self.child.try_wait().ok().flatten().is_none() {
                let _ = self.child.kill();
            }
            let _ = self.child.wait();
        }
        thread::sleep(Duration::from_millis(150));
    }
}
