[out:json][timeout:90][bbox:-24.36,-47.02,-24.00,-46.64];
(
  rel["boundary"="administrative"]["admin_level"="8"]["name"="Itanhaém"];
  way["natural"="coastline"];
  way["highway"]["ref"~"^SP-0?55$"];
  node["place"~"^(suburb|neighbourhood|quarter|hamlet|village|town|locality)$"];
  way["place"~"^(suburb|neighbourhood|quarter)$"];
  way["waterway"="river"]["name"="Rio Itanhaém"];
);
out geom;
