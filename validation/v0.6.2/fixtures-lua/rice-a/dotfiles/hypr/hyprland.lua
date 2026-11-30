-- RiceKit test configuration for rice-a
hl.config({
  general = {
    gaps_in = 8,
    gaps_out = 16,
    border_size = 2,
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
