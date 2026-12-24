use super::{brand_frames::*, theme::*};
use ratatui::{Frame, layout::Rect, style::Color, widgets::Paragraph};
pub const STILL: usize = SMALL.len() - 1;
pub fn frame(ms: u64) -> usize {
    ((ms / DELAY_MS) as usize).min(STILL)
}

pub fn paint(f: &mut Frame, a: Rect, t: Theme, index: usize) {
    let (pixels, n): (&[u8], usize) = match a.width {
        6 => (MARK[0], 6),
        36 => (LARGE[index], 36),
        _ => (SMALL[index], 20),
    };
    if t.ascii() {
        let text = if n == 6 {
            " .---.\n (o o)\n '--/"
        } else {
            "    .------.\n   / .----. \\\n  | ( o  o ) | /\n   \\ '----' _/\n  --'------'"
        };
        f.render_widget(
            Paragraph::new(text).style(t.accent()),
            Rect {
                y: a.y + (a.height.saturating_sub(5)) / 2,
                ..a
            },
        );
        return;
    }
    let sample = |x, y| {
        let i = (y * n + x) * 4;
        &pixels[i..i + 4]
    };
    let buf = f.buffer_mut();
    if t.mode == Mode::Braille {
        for y in 0..n.div_ceil(4) {
            for x in 0..n / 2 {
                let mut bits = 0;
                for dy in 0..4 {
                    for dx in 0..2 {
                        if 4 * y + dy >= n {
                            continue;
                        }
                        let p = sample(x * 2 + dx, y * 4 + dy);
                        if p[2] > 90 || p[1] > 90 {
                            bits |= 1 << [[0, 1, 2, 6], [3, 4, 5, 7]][dx][dy]
                        }
                    }
                }
                if bits != 0 {
                    buf[(a.x + a.width / 4 + x as u16, a.y + a.height / 4 + y as u16)]
                        .set_char(char::from_u32(0x2800 + bits).unwrap())
                        .set_style(t.accent());
                }
            }
        }
        return;
    }
    for y in 0..n / 2 {
        for x in 0..n {
            let cell = &mut buf[(a.x + x as u16, a.y + y as u16)];
            let Color::Rgb(r, g, b) = cell.bg else {
                continue;
            };
            let blend = |p: &[u8]| {
                let channel = |i: usize, c: u8| {
                    p[i].saturating_add(
                        ((u16::from(c) * (255 - u16::from(p[3])) + 127) / 255) as u8,
                    )
                };
                Color::Rgb(channel(0, r), channel(1, g), channel(2, b))
            };
            let top = sample(x, y * 2);
            let bot = sample(x, y * 2 + 1);
            if top[3] == 0 && bot[3] == 0 {
                continue;
            }
            let (u, l) = (blend(top), blend(bot));
            if top[3] == 0 {
                cell.set_char('▄').set_fg(l);
            } else if u == l {
                cell.set_char('█').set_fg(u);
            } else {
                cell.set_char('▀').set_fg(u).set_bg(l);
            }
        }
    }
}
