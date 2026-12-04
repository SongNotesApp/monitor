//! On X11, keep the window chromeless even when GPUI falls back to server-side decorations
//! (no compositor, or the window manager does not advertise `_GTK_FRAME_EXTENTS`). The app already
//! requests client-side decorations; this sets `_MOTIF_WM_HINTS` so the window manager draws no frame.

/// Sets Motif decorations off on this process's X11 windows. No-op when `DISPLAY` is unset (native
/// Wayland) or when no window of this process is listed yet; call again after the window maps.
pub fn apply() {
    #[cfg(all(unix, not(target_os = "macos")))]
    if std::env::var_os("DISPLAY").is_some() {
        let _ = apply_x11();
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
fn apply_x11() -> Result<(), Box<dyn std::error::Error>> {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{ConnectionExt, PropMode};
    use x11rb::wrapper::ConnectionExt as _;

    let (conn, screen_num) = x11rb::connect(None)?;
    let root = conn.setup().roots[screen_num].root;
    let pid = std::process::id();
    let motif = intern(&conn, b"_MOTIF_WM_HINTS")?;
    let net_pid = intern(&conn, b"_NET_WM_PID")?;
    let net_list = intern(&conn, b"_NET_CLIENT_LIST")?;
    let mut windows = property_windows(&conn, root, net_list)?;
    windows.extend(conn.query_tree(root)?.reply()?.children);
    windows.sort_unstable();
    windows.dedup();
    // flags = MWM_HINTS_DECORATIONS (1 << 1), decorations = 0 (no frame).
    let hints: [u32; 5] = [1 << 1, 0, 0, 0, 0];
    for w in windows {
        if window_pid(&conn, w, net_pid)? != Some(pid) {
            continue;
        }
        conn.change_property32(PropMode::REPLACE, w, motif, motif, &hints)?;
    }
    conn.flush()?;
    Ok(())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn intern(conn: &impl x11rb::connection::Connection, name: &[u8]) -> Result<x11rb::protocol::xproto::Atom, Box<dyn std::error::Error>> {
    use x11rb::protocol::xproto::ConnectionExt;
    Ok(conn.intern_atom(false, name)?.reply()?.atom)
}

#[cfg(all(unix, not(target_os = "macos")))]
fn property_windows(
    conn: &impl x11rb::connection::Connection,
    window: x11rb::protocol::xproto::Window,
    atom: x11rb::protocol::xproto::Atom,
) -> Result<Vec<x11rb::protocol::xproto::Window>, Box<dyn std::error::Error>> {
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt};
    let reply = conn.get_property(false, window, atom, AtomEnum::WINDOW, 0, 8192)?.reply()?;
    Ok(reply.value32().map(|it| it.collect()).unwrap_or_default())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn window_pid(
    conn: &impl x11rb::connection::Connection,
    window: x11rb::protocol::xproto::Window,
    atom: x11rb::protocol::xproto::Atom,
) -> Result<Option<u32>, Box<dyn std::error::Error>> {
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt};
    let reply = conn.get_property(false, window, atom, AtomEnum::CARDINAL, 0, 1)?.reply()?;
    Ok(reply.value32().and_then(|mut it| it.next()))
}
