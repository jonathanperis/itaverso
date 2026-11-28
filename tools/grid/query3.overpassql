[out:json][timeout:120][bbox:-24.36,-47.02,-24.00,-46.64];
(
  way["natural"="water"]["water"~"^(river|estuary|stream|canal|oxbow|lagoon)$"];
  relation["natural"="water"]["water"~"^(river|estuary|stream|canal|oxbow|lagoon)$"];
  way["waterway"="riverbank"];
  relation["waterway"="riverbank"];
  way["waterway"~"^(river|stream|canal)$"];
);
out geom;
