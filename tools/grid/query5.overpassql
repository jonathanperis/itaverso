[out:json][timeout:180][bbox:-24.36,-47.02,-24.00,-46.64];
way["natural"="coastline"]->.coast;
(
  way["natural"="beach"];
  relation["natural"="beach"];
  way["building"](around.coast:250);
  way["man_made"~"^(pier|groyne|breakwater)$"](around.coast:250);
);
out geom qt;
