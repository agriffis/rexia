# Builds ~/tidepool, a small sample project with a git history, and quiet configs for the
# programs the showcase runs. Every pane sources this; the first one builds, the rest wait.
if mkdir ~/.tidepool-lock 2>/dev/null; then
  mkdir -p ~/tidepool/tidepool ~/tidepool/src ~/tidepool/data ~/tidepool/assets \
    ~/.config/btop ~/.config/nvim ~/.config/bat ~/.config/fastfetch
  cd ~/tidepool || return

  cat >~/.config/btop/btop.conf <<'EOF'
color_theme = "TTY"
theme_background = False
shown_boxes = "cpu mem"
show_gpu_info = "Off"
show_disks = False
custom_cpu_name = "tidepool station"
update_ms = 500
rounded_corners = True
graph_symbol = "braille"
EOF
  cat >~/.config/nvim/init.lua <<'EOF'
vim.o.termguicolors = false
vim.o.number = true
vim.o.cursorline = true
vim.o.wrap = false
vim.o.laststatus = 0
vim.o.ruler = true
vim.o.shortmess = vim.o.shortmess .. "I"
vim.o.swapfile = false
EOF
  cat >~/.config/bat/config <<'EOF'
--theme=ansi
--style=numbers,header,grid
--paging=never
EOF
  cat >~/.config/fastfetch/config.jsonc <<'EOF'
{
  "logo": { "type": "small" },
  "modules": ["os", "kernel", "shell", "terminal", "break", "colors"]
}
EOF

  git init -q -b main
  git config alias.lg "log --graph --oneline --decorate -n 24"
  git config user.name "Mara Okafor"
  git config user.email "mara@tidepool.example"
  commit() {
    git add -A
    GIT_AUTHOR_DATE="$1" GIT_COMMITTER_DATE="$1" git commit -q -m "$2"
  }

  cat >README.md <<'EOF'
# tidepool

Watches the sensors in a rock pool and warns before the tide turns.

## Sensors

| Sensor     | Every |
| ---------- | ----- |
| `thermo`   | 30 s  |
| `salinity` | 2 min |
| `level`    | 10 s  |

## Run it

```sh
python -m tidepool watch --pool north
```

- Readings land in `data/readings.json`.
- A falling level two hours before low tide sends an alert.
EOF
  commit "2026-11-02T09:14:00" "Describe the sensors and how to run the watcher"

  cat >tidepool/sensors.py <<'EOF'
"""Reads the pool's sensors and decides when the tide is turning."""

from dataclasses import dataclass
from statistics import mean

FALLING = -0.4  # centimetres per minute


@dataclass
class Reading:
    sensor: str
    value: float
    minute: int


def trend(readings: list[Reading]) -> float:
    """The average change per minute across the last readings."""
    steps = [
        (b.value - a.value) / max(b.minute - a.minute, 1)
        for a, b in zip(readings, readings[1:])
    ]
    return mean(steps) if steps else 0.0


def tide_turning(levels: list[Reading]) -> bool:
    return len(levels) >= 3 and trend(levels[-6:]) < FALLING


def summary(readings: list[Reading]) -> dict[str, float]:
    by_sensor: dict[str, list[float]] = {}
    for reading in readings:
        by_sensor.setdefault(reading.sensor, []).append(reading.value)
    return {name: round(mean(values), 2) for name, values in by_sensor.items()}
EOF
  commit "2026-11-03T16:40:00" "Add sensor readings and the tide trend"

  cat >src/reading.rs <<'EOF'
//! Parses the line protocol the pool's microcontroller sends over serial.

#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    pub sensor: Sensor,
    pub value: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Sensor {
    Thermo,
    Salinity,
    Level,
}

/// Parses `level=41.8` into a reading.
pub fn parse(line: &str) -> Option<Reading> {
    let (name, value) = line.trim().split_once('=')?;
    let sensor = match name {
        "thermo" => Sensor::Thermo,
        "salinity" => Sensor::Salinity,
        "level" => Sensor::Level,
        _ => return None,
    };
    Some(Reading { sensor, value: value.parse().ok()? })
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_a_level() {
        assert_eq!(super::parse("level=41.8").unwrap().value, 41.8);
    }
}
EOF
  commit "2026-11-05T11:02:00" "Parse the serial line protocol in Rust"

  cat >data/readings.json <<'EOF'
{
  "pool": "north",
  "tide": { "low": "14:52", "high": "21:07", "falling": true },
  "readings": [
    { "sensor": "level", "value": 44.1, "minute": 0 },
    { "sensor": "level", "value": 43.4, "minute": 1 },
    { "sensor": "level", "value": 42.6, "minute": 2 },
    { "sensor": "thermo", "value": 13.8, "minute": 2 },
    { "sensor": "salinity", "value": 34.9, "minute": 2 },
    { "sensor": "level", "value": 41.8, "minute": 3 }
  ]
}
EOF
  commit "2026-11-06T08:30:00" "Record a morning of readings from the north pool"

  python3 - <<'EOF'
import struct, zlib
width, height = 16, 16
rows = b"".join(
    b"\x00" + bytes(c for x in range(width) for c in (20 + x * 12, 90 + y * 9, 160 + x * 4))
    for y in range(height)
)
def chunk(kind, data):
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
png += chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b"")
open("assets/icon.png", "wb").write(png)
EOF
  commit "2026-11-08T19:21:00" "Add an icon for the dashboard"

  for message in \
    "Warn two hours before low tide" \
    "Average readings per sensor in the summary" \
    "Ignore sonar echoes off the far wall" \
    "Retry the serial port after a brownout" \
    "Name pools in the config instead of by index" \
    "Round temperatures to a tenth of a degree" \
    "Sample salinity every two minutes, not every ten seconds" \
    "Keep a week of readings and drop the rest" \
    "Show the next low tide in the summary"; do
    day=$((day + 1))
    echo "$message" >>CHANGES
    commit "2026-11-$((9 + day))T1$((day % 10)):0$((day % 6)):00" "$message"
  done
  git tag v0.3.0 HEAD~3
  git tag v0.4.0

  sed -i 's/FALLING = -0.4  # centimetres per minute/FALLING = -0.25  # centimetres per minute, tuned on the north pool/' \
    tidepool/sensors.py
  sed -i 's/return len(levels) >= 3 and trend(levels\[-6:\]) < FALLING/recent = levels[-6:]\n    return len(recent) >= 3 and trend(recent) < FALLING/' \
    tidepool/sensors.py
  touch ~/tidepool/.ready
else
  while [ ! -e ~/tidepool/.ready ]; do sleep 0.1; done
fi
