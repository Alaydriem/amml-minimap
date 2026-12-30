# The steps of minimap's in-game run, for amml's runner (docs/ingame.md in amml). The run enters the world, waits for
# the chunk, world name, colour and biome lines, posts one chat command that changes a block, and checks the lines of
# the mod and the loader. The cursor clip and the world map close rows are attended: the background run is never the
# foreground window. It then shows the players: the own head in place of the arrow on both maps, with the player list
# and a turn of the player. The pictures are then compared, so a step that did not happen fails.
# MINIMAP_INGAME_HEAD_SCALE (default 1.0) sets players.head_scale for the run; with another value than 1.0 the two
# head pictures get the suffix -large. The manager reads config.hcl only at its start, so a second size is a second run.

players_head_scale="${MINIMAP_INGAME_HEAD_SCALE:-1.0}"
players_suffix=""
[ "$players_head_scale" = "1.0" ] || players_suffix="-large"

# types one chat command: `/` opens the chat with the slash, then the text and Enter
chat_command() {
  local text="$1" i
  post_key 191
  sleep 1
  for (( i = 0; i < ${#text}; i++ )); do
    post_char "${text:$i:1}" > /dev/null
  done
  post_key 13
  sleep 1
}

# waits up to $2 s until the minimap run config matches the extended regex $1
wait_config() {
  local waited=0
  while [ "$waited" -lt "$2" ]; do
    grep -q -E -- "$1" "$(mod_dir @alaydriem/minimap)/config/config.hcl" 2> /dev/null && return 0
    sleep 1
    waited=$(( waited + 1 ))
  done
  echo "the minimap run config did not match '$1' within $2 s"
  return 1
}

# picture reads for the checks: `size` of a picture, the `dpi` of the game window, the percent of a rectangle that has
# one colour (`near`), and the number of pixels of a rectangle that differ between two pictures (`changed`). -1 when a
# picture is missing
players_px() {
  local helper="$out_dir/players-px.ps1"
  if [ ! -f "$helper" ]; then
    cat > "$helper" <<'PS'
param([string]$Mode, [string]$A, [string]$B, [int]$X, [int]$Y, [int]$W, [int]$H)
if ($Mode -eq 'dpi') {
  Add-Type -Namespace Game -Name Window -MemberDefinition '[DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr hwnd); [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);'
  [Game.Window]::SetThreadDpiAwarenessContext([IntPtr](-4)) | Out-Null
  [Game.Window]::GetDpiForWindow((Get-Process -Id ([int]$A)).MainWindowHandle)
  exit 0
}
Add-Type -AssemblyName System.Drawing
if (-not (Test-Path $A)) { -1; exit 0 }
$first = [System.Drawing.Bitmap]::FromFile($A)
if ($Mode -eq 'size') { "$($first.Width) $($first.Height)"; exit 0 }
if ($Mode -eq 'changed') {
  if (-not (Test-Path $B)) { -1; exit 0 }
  $second = [System.Drawing.Bitmap]::FromFile($B)
}
$count = 0
for ($py = $Y; $py -lt $Y + $H; $py++) {
  for ($px = $X; $px -lt $X + $W; $px++) {
    $p = $first.GetPixel($px, $py)
    if ($Mode -eq 'near') {
      # the colour of a card of the world map (53, 57, 69); the map behind it is (59, 59, 69)
      if ([Math]::Abs($p.R - 53) -le 3 -and [Math]::Abs($p.G - 57) -le 3 -and [Math]::Abs($p.B - 69) -le 3) { $count++ }
    } else {
      $q = $second.GetPixel($px, $py)
      if ([Math]::Abs($p.R - $q.R) + [Math]::Abs($p.G - $q.G) + [Math]::Abs($p.B - $q.B) -gt 60) { $count++ }
    }
  }
}
if ($Mode -eq 'near') { [int](100 * $count / ($W * $H)) } else { $count }
PS
  fi
  local mode="$1" a="${2:-}" b="${3:-}"
  [ "$mode" = "dpi" ] || { [ -z "$a" ] || a="$(cygpath -w "$a")"; [ -z "$b" ] || b="$(cygpath -w "$b")"; }
  powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "$(cygpath -w "$helper")" \
    -Mode "$mode" -A "$a" -B "$b" -X "${4:-0}" -Y "${5:-0}" -W "${6:-0}" -H "${7:-0}" | tr -d '\r'
}

# reads the window size from map.png and its DPI; the UI is laid out in points of DPI / 96 pixels
players_window() {
  local size dpi
  size="$(players_px size "$out_dir/map.png")"
  players_width="${size% *}"
  players_height="${size#* }"
  dpi="$(players_px dpi "$game_pid")"
  [[ "$dpi" =~ ^[1-9][0-9]*$ ]] || dpi=96
  players_dpi="$dpi"
}

# $1 points as pixels of the window
players_points() { echo $(( $1 * players_dpi / 96 )); }

# the checks on the pictures in $1. The minimap centre follows from the default size and margins of the minimap
players_picture_checks() {
  local dir="$1" scale cx cy half got x w
  local window="window ${players_width}x${players_height} at ${players_dpi} dpi"
  scale="${players_head_scale%.*}"
  cx=$(( players_width - 20 - players_width * 75 / 1000 ))
  cy=$(( 20 + players_width * 75 / 1000 ))
  # half of a head with its outline, in pixels
  half=$(( 18 * scale ))

  # inside the head, where the arrow is when players are off
  got="$(players_px changed "$dir/players-off.png" "$dir/players-map$players_suffix.png" \
    $(( cx - half * 3 / 4 )) $(( cy - half * 3 / 4 )) $(( half * 3 / 2 )) $(( half * 3 / 2 )))"
  if [ "$got" -ge $(( half * half * 9 / 16 )) ]; then ok "head drawn in place of the arrow ($got pixels changed)"; else
    fail "head not drawn" "$got pixels changed at the minimap centre $cx,$cy between players-off and players-map$players_suffix, $window"; fi

  x="$(players_points 19)"
  w="$(players_points 8)"
  got="$(players_px near "$dir/players-world-map$players_suffix.png" "" "$x" "$(players_points 32)" "$w" "$(players_points 416)")"
  if [ "$got" -ge 95 ]; then ok "world map open (tools card $got percent)"; else
    fail "world map not open" "no tools card in players-world-map$players_suffix ($got percent), $window"; fi

  got="$(players_px near "$dir/players-list.png" "" "$x" "$(players_points 500)" "$w" "$(players_points 80)")"
  local before
  before="$(players_px near "$dir/players-world-map$players_suffix.png" "" "$x" "$(players_points 500)" "$w" "$(players_points 80)")"
  if [ "$got" -ge 95 ] && [ "$before" -ge 0 ] && [ "$before" -lt 50 ]; then ok "player list open (list card $got percent)"; else
    fail "player list not open" "list card $got percent in players-list, $before percent before the click, $window"; fi

  # left of the head, where the pointer goes after the turn to yaw 90 (west)
  got="$(players_px changed "$dir/players-map$players_suffix.png" "$dir/players-map-turned.png" \
    $(( cx - half * 5 / 3 )) $(( cy - half / 2 )) $(( half * 2 / 3 - 1 )) "$half")"
  if [ "$got" -ge $(( half * half / 12 )) ]; then ok "player turned (pointer left of the head, $got pixels changed)"; else
    fail "player not turned" "$got pixels changed left of the head between players-map$players_suffix and players-map-turned, $window"; fi
}

# the world map is opened with a posted M; the click is on the Players row of the tools card
players_steps() {
  wait_line minimap "minimap players ready reads=1 faces=1" 30 || true
  wait_line heads "heads face uploaded" 30 || true
  shot players-off
  echo "--- cycle players (F3+H)"
  post_chord 114,72
  if wait_config 'show *= *1' 10; then
    players_chord="yes"
  fi
  sleep 1
  shot "players-map$players_suffix"
  echo "--- world map"
  post_key 77
  sleep 3
  shot "players-world-map$players_suffix"
  players_window
  # the Players row is at a fixed place in points from the top left corner
  post_click "$(awk -v p="$(players_points 166)" -v s="$players_width" 'BEGIN{printf "%.5f", p/s}')" \
    "$(awk -v p="$(players_points 245)" -v s="$players_height" 'BEGIN{printf "%.5f", p/s}')"
  sleep 2
  shot players-list
  post_key 77
  sleep 2
  echo "--- turn"
  chat_command "tp @s ~ ~ ~ 90 0"
  sleep 3
  shot players-map-turned
}

# the mod reads <mod>/config/config.hcl; telemetry on writes probe_us_mean to telemetry.csv in the mod data folder
ingame_setup() {
  local config_dir
  config_dir="$(mod_dir @alaydriem/minimap)/config"
  mkdir -p "$config_dir"
  printf 'debug {\n  telemetry = true\n}\nplayers {\n  show = 0\n  head_scale = %s\n}\n' "$players_head_scale" > "$config_dir/config.hcl"
  echo "wrote the minimap run config (telemetry on, players off, head size $players_head_scale) to $config_dir/config.hcl"
  # one chosen player who is offline, with a long name, for a row in the player list. The data folder is that of the
  # copy of the mod that the runner installed for this run
  local data_dir_of_mod
  data_dir_of_mod="$(mod_dir @alaydriem/minimap)/data"
  if [ -e "$data_dir_of_mod/players.json" ]; then
    echo "$data_dir_of_mod/players.json is there already; it is not written over"
    exit 1
  fi
  mkdir -p "$data_dir_of_mod"
  printf '{ "version": 1, "players": [ { "uuid": "0badc0de0badc0de0badc0de0badc0de", "name": "Bartholomew Longmeadow of the Far Harbor" } ] }\n' \
    > "$data_dir_of_mod/players.json"
  echo "wrote one chosen offline player to $data_dir_of_mod/players.json"
}

ingame_play() {
  wait_line modmanager "manager enabled" 180 || true
  wait_line minimap "minimap linked" 120 || true
  wait_line loader 'top screen name .*hud_screen' 120 || return 0
  sleep 5
  alive || return 0
  wait_line minimap "minimap world entered dimension=0" 30 || true
  wait_line minimap "minimap chunks read loaded=(3[2-9]|[4-9][0-9]|[1-9][0-9]{2,})" 60 || true
  wait_line minimap "minimap world named kind=local folder=1" 30 || true
  wait_line minimap "minimap colours source=vanilla" 30 || true
  wait_line minimap "minimap biome named" 30 || true
  shot map
  echo "--- block change (setblock)"
  chat_command "setblock ~2 ~ ~ stone"
  wait_line minimap "minimap block changes on" 15 || true
  wait_line minimap "minimap block change column" 15 || true
  players_steps
}

ingame_check() {
  local area root folder_hit="" telemetry_csv
  check minimap "minimap linked" "link"
  check loader 'event offered .*"world\.block_changed"' "event offered world.block_changed"
  for area in world.chunk_read world.map_color world.biomes client.world_info; do
    check loader "area adapter .*\"${area//./\.}\"" "area adapter $area"
  done
  check minimap "minimap world entered dimension=0" "world entered (dimension 0)"
  check minimap "minimap chunks read loaded=(3[2-9]|[4-9][0-9]|[1-9][0-9]{2,})" "chunks read (loaded 32 or more)"
  check minimap "minimap world named kind=local folder=1" "world named (local, folder)"
  for root in "${world_roots[@]}"; do
    [ -d "$root/$world/@alaydriem/minimap/data" ] && folder_hit="$root/$world/@alaydriem/minimap/data"
  done
  if [ -n "$folder_hit" ]; then
    ok "world data folder $folder_hit"
  else
    fail "no @alaydriem/minimap/data folder in the world $world"
  fi
  check minimap "minimap colours source=vanilla" "colours source vanilla"
  check minimap "minimap biome named.*name[=:\" ]+[A-Za-z_]" "biome named with a name"
  check minimap "minimap block changes on" "block changes on"
  check minimap "minimap block change column" "block change column"
  info "cursor clip and world map close rows are attended" "$(count_lines minimap 'minimap cursor clip') clip lines seen; window.cursor_clip is checked by compat"
  check minimap "minimap world left" "close: world left"
  check minimap "minimap players ready reads=1 faces=1" "players ready (reads and faces)"
  check heads "heads face ready source=(skin|persona)" "Heads cut the own face"
  check heads "heads face uploaded actor=-?[0-9]+" "Heads uploaded the own face"
  if [ "$(count_lines minimap "minimap players not read")" -eq 0 ]; then
    ok "no players not read line"
  else
    fail "players not read" "$(count_lines minimap "minimap players not read") lines"
  fi
  if [ -n "${players_chord:-}" ]; then ok "F3+H set players.show = 1"; else fail "F3+H did not set players.show = 1"; fi
  players_picture_checks "$out_dir"
  telemetry_csv=$(find "${folder_hit:-/nonexistent}" "$(mod_dir @alaydriem/minimap)" -name telemetry.csv -newer "$log_marker" 2> /dev/null | head -n 1)
  if [ -n "$telemetry_csv" ]; then
    info "probe_us_mean ($telemetry_csv)" "$(awk -F, 'NR==1{for(i=1;i<=NF;i++) if($i=="probe_us_mean") c=i; next} c&&$c!=""{s+=$c; n++; if($c>m) m=$c} END{if(n) printf "mean %.1f us, max %.1f us, %d rows", s/n, m, n; else print "no rows"}' "$telemetry_csv")"
    cp "$telemetry_csv" "$out_dir/telemetry.csv"
  else
    info "probe_us_mean" "no telemetry.csv written in this run"
  fi
  local name
  for name in map players-off "players-map$players_suffix" "players-world-map$players_suffix" players-list players-map-turned; do
    [ -f "$out_dir/$name.png" ] && info "screenshot" "$out_dir/$name.png"
  done
  return 0
}
