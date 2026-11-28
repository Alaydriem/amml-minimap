# The steps of minimap's in-game run, for amml's runner (docs/ingame.md in amml). The run enters the world, waits for
# the chunk, world name, colour and biome lines, posts one chat command that changes a block, and checks the lines of
# the mod and the loader. The cursor clip and the world map close rows are attended: the background run is never the
# foreground window.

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

# the mod reads <mod>/config/config.hcl; telemetry on writes probe_us_mean to telemetry.csv in the mod data folder
ingame_setup() {
  local config_dir
  config_dir="$(mod_dir @alaydriem/minimap)/config"
  mkdir -p "$config_dir"
  printf 'debug {\n  telemetry = true\n}\n' > "$config_dir/config.hcl"
  echo "wrote the minimap run config (telemetry on) to $config_dir/config.hcl"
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
  telemetry_csv=$(find "${folder_hit:-/nonexistent}" "$(mod_dir @alaydriem/minimap)" -name telemetry.csv -newer "$log_marker" 2> /dev/null | head -n 1)
  if [ -n "$telemetry_csv" ]; then
    info "probe_us_mean ($telemetry_csv)" "$(awk -F, 'NR==1{for(i=1;i<=NF;i++) if($i=="probe_us_mean") c=i; next} c&&$c!=""{s+=$c; n++; if($c>m) m=$c} END{if(n) printf "mean %.1f us, max %.1f us, %d rows", s/n, m, n; else print "no rows"}' "$telemetry_csv")"
  else
    info "probe_us_mean" "no telemetry.csv written in this run"
  fi
  [ -f "$out_dir/map.png" ] && info "screenshot" "$out_dir/map.png"
  return 0
}
