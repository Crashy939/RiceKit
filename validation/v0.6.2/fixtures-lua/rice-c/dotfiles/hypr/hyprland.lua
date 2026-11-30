-- RiceKit test configuration for rice-c
hl.config({
  general = {
    gaps_in = 2,
    gaps_out = 4,
    border_size = 1,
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
