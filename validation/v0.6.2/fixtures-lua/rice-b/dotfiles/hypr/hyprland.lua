-- RiceKit test configuration for rice-b
hl.config({
  general = {
    gaps_in = 12,
    gaps_out = 24,
    border_size = 4,
  },
  input = {
    kb_layout = "us",
  },
  misc = {
    disable_hyprland_logo = true,
  },
})
-- Emergency terminal access and compositor recovery.
hl.bind("SUPER + Return", function() hl.exec("kitty") end)
hl.bind("SUPER + Q", function() hl.exec("hyprctl exit") end)
