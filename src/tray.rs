//! The right-click menu window drawn by the island.

use super::*;

impl App {
    pub(super) unsafe fn draw_tray_menu(&self) {
        if let Some(menu) = &self.tray_menu {
            menu.draw(self);
        }
    }

    pub(super) unsafe fn show_tray_menu(&mut self) -> Result<()> {
        if self.tray_menu.is_none() {
            let instance: HINSTANCE = GetModuleHandleW(None)?.into();
            let (width, height) = ((MENU_W * self.scale) as i32, (MENU_H * self.scale) as i32);
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                w!("Rusty IslandMenuWindow"),
                w!(""),
                WS_POPUP,
                0,
                0,
                width,
                height,
                self.hwnd,
                None,
                instance,
                None,
            )?;
            let renderer = Renderer::new(width, height, self.scale * 96.0)?;
            let logo = renderer.decode(include_bytes!("../assets/rusty-island-menu.png")).ok().map(|(bitmap, _)| bitmap);
            self.tray_menu = Some(TrayMenu {
                hwnd,
                renderer,
                logo,
                hover: None,
                tracking: false,
                page: MenuPage::Root,
                displays: Vec::new(),
                shown: Instant::now(),
                below: false,
                height: MENU_H,
            });
        }

        let menu_hwnd = self.tray_menu.as_ref().unwrap().hwnd;
        let mut cursor = POINT::default();
        let _ = GetCursorPos(&mut cursor);
        let monitor = MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let work = if GetMonitorInfoW(monitor, &mut info).as_bool() {
            info.rcWork
        } else {
            RECT { left: 0, top: 0, right: GetSystemMetrics(SM_CXSCREEN), bottom: GetSystemMetrics(SM_CYSCREEN) }
        };
        let width = (MENU_W * self.scale) as i32;
        let height = (MENU_H * self.scale) as i32;
        let left = (cursor.x - width + 18).clamp(work.left, (work.right - width).max(work.left));
        let mut top = cursor.y - height - 8;
        let below = top < work.top;
        if below {
            top = cursor.y + 8;
        }
        top = top.clamp(work.top, (work.bottom - height).max(work.top));
        if let Some(menu) = self.tray_menu.as_mut() {
            menu.page = MenuPage::Root;
            menu.hover = None;
            menu.tracking = false;
            menu.displays = extra::displays();
            menu.shown = Instant::now();
            menu.below = below;
            if menu.height != MENU_H {
                let _ = menu.renderer.resize(width, height, self.scale * 96.0);
                menu.height = MENU_H;
            }
        }
        self.menu_drag = None;
        let _ = SetWindowPos(menu_hwnd, HWND_TOPMOST, left, top, width, height, SWP_NOACTIVATE);
        self.draw_tray_menu();
        let _ = ShowWindow(menu_hwnd, SW_SHOWNOACTIVATE);
        let _ = SetCapture(menu_hwnd);
        // Frames of the opening animation (the timer stops itself).
        let _ = SetTimer(menu_hwnd, 1, 15, None);
        Ok(())
    }

    pub(super) unsafe fn close_tray_menu(&self) {
        if let Some(menu) = &self.tray_menu {
            let _ = ShowWindow(menu.hwnd, SW_HIDE);
            if GetCapture() == menu.hwnd {
                let _ = ReleaseCapture();
            }
        }
    }

    pub(super) unsafe fn menu_mouse_move(&mut self, hwnd: HWND, point: (f32, f32)) {
        if let Some(menu) = self.tray_menu.as_mut().filter(|menu| menu.hwnd == hwnd) {
            let hit = menu.hit(point);
            menu.hover = hit.map(MenuHit::hover_index);
        }
        self.draw_tray_menu();
    }

    pub(super) unsafe fn activate_menu_hit(&mut self, hit: Option<MenuHit>) {
        let Some(hit) = hit else {
            self.close_tray_menu();
            return;
        };
        match hit {
            // Sliders act while pressed (menu_slide); releasing over one does nothing more.
            MenuHit::Slider(_) => {}
            MenuHit::Mute => {
                let muted = self.signals.info.lock().unwrap().volume.is_some_and(|(_, m)| m);
                watch::set_mute(!muted);
                if let Some((_, m)) = self.signals.info.lock().unwrap().volume.as_mut() {
                    *m = !muted;
                }
                self.draw_tray_menu();
            }
            MenuHit::Back => {
                if let Some(menu) = &mut self.tray_menu {
                    menu.page = MenuPage::Root;
                    menu.hover = None;
                }
                self.fit_tray_menu();
                self.draw_tray_menu();
            }
            MenuHit::Page(page) => {
                self.close_tray_menu();
                self.go(page);
                self.open = true;
                self.settings_open = false;
                self.settings_tab = 0;
                self.peek = None;
                self.set_hidden(false);
                self.retarget();
                self.draw(self.hwnd);
            }
            MenuHit::Display(index) => {
                let selected = self.tray_menu.as_ref().and_then(|menu| menu.displays.get(index)).cloned();
                if let Some(display) = selected {
                    self.screen = display.device.clone();
                    extra::save_screen(&self.screen);
                    let width = (WIN_W * self.scale) as i32;
                    let x = display.left + (display.width - width) / 2;
                    let _ = SetWindowPos(self.hwnd, HWND_TOPMOST, x, display.top, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
                }
                self.close_tray_menu();
            }
            MenuHit::Root(index) => match index {
                0 => {
                    self.dynamic = !self.dynamic;
                    extra::save_dynamic(self.dynamic);
                    self.tick(self.hwnd);
                    self.draw_tray_menu();
                }
                1 => {
                    self.pinned = !self.pinned;
                    self.open = self.pinned;
                    self.retarget();
                    self.draw(self.hwnd);
                    self.draw_tray_menu();
                }
                2 => {
                    self.startup = !self.startup;
                    extra::set_autostart(self.startup);
                    self.draw_tray_menu();
                }
                3 => {
                    self.quiet = !self.quiet;
                    self.dnd_until = None;
                    extra::save_quiet(self.quiet);
                    if self.quiet && !self.open {
                        self.peek = None;
                    }
                    self.retarget();
                    self.draw(self.hwnd);
                    self.draw_tray_menu();
                }
                4 => {
                    if let Some(menu) = &mut self.tray_menu {
                        menu.page = MenuPage::Pages;
                        menu.hover = None;
                    }
                    self.fit_tray_menu();
                    self.draw_tray_menu();
                }
                5 => {
                    if let Some(menu) = &mut self.tray_menu {
                        menu.page = MenuPage::Displays;
                        menu.hover = None;
                    }
                    self.fit_tray_menu();
                    self.draw_tray_menu();
                }
                6 => {
                    self.close_tray_menu();
                    self.open = true;
                    self.settings_open = true;
                    self.settings_tab = 2;
                    self.peek = None;
                    self.set_hidden(false);
                    self.retarget();
                    self.draw(self.hwnd);
                }
                7 => {
                    self.close_tray_menu();
                    if let Err(e) = extra::check_updates(self.english) {
                        self.note = if self.english { format!("Updates unavailable: {e}") } else { format!("Mises à jour indisponibles : {e}") };
                        self.done = true;
                        if !self.quiet {
                            self.peek = Some(Instant::now() + Duration::from_secs(5));
                        }
                        self.retarget();
                    }
                }
                8 => {
                    self.close_tray_menu();
                    self.set_hidden(!self.hidden_by_user);
                    self.tick(self.hwnd);
                }
                9 => {
                    self.close_tray_menu();
                    let _ = DestroyWindow(self.hwnd);
                }
                _ => {}
            },
        }
    }

    /// A slider of the tray menu follows the pointer: volume right away, brightness through the watch thread.
    pub(super) unsafe fn menu_slide(&mut self, x: f32) {
        let level = menu::slider_level(x);
        match self.menu_drag {
            Some(0) => {
                watch::set_volume(level);
                self.signals.info.lock().unwrap().volume = Some((level, false));
            }
            Some(_) => {
                if self.signals.info.lock().unwrap().light_kind != light::Kind::None {
                    self.signals.request_light((level * 100.0).round() as u8);
                }
            }
            None => return,
        }
        self.draw_tray_menu();
    }

    /// The tray menu is on screen (volume and brightness previews stay off meanwhile).
    pub(super) fn menu_visible(&self) -> bool {
        self.tray_menu.as_ref().is_some_and(|menu| unsafe { IsWindowVisible(menu.hwnd).as_bool() })
    }

    /// Resizes the menu window to its page, keeping the edge nearest the tray icon in place.
    pub(super) unsafe fn fit_tray_menu(&mut self) {
        let scale = self.scale;
        let Some(menu) = self.tray_menu.as_mut() else { return };
        let height = menu.page_height();
        if (height - menu.height).abs() < 0.5 {
            return;
        }
        let mut rect = RECT::default();
        let _ = GetWindowRect(menu.hwnd, &mut rect);
        let (w, h) = ((MENU_W * scale) as i32, (height * scale) as i32);
        let top = if menu.below { rect.top } else { rect.bottom - h };
        if menu.renderer.resize(w, h, scale * 96.0).is_ok() {
            let _ = SetWindowPos(menu.hwnd, HWND_TOPMOST, rect.left, top, w, h, SWP_NOACTIVATE);
            menu.height = height;
        }
    }
}