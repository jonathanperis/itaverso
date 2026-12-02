# Photo audit: every cell against real imagery (#149)

Updated 2026-12-02T21:19:27.402Z. 2330 cells scored, **603 suspect**, 2 not scored (render incomplete). Reasons: water invented 9, classes 346, missing 39, roads 254, structure 82, orientation 87, shift 6, roofs no road 8.

Each stitched core is compared, inside the audit job only, with the Google 3D render of the same cell (same grid camera as generation) and with Google 2D satellite reprojected to our view at ground level; then with OpenStreetMap roads and water. The Google images are never stored or shown: this page has numbers, and crops of **our drawing and OSM only** (left the core; right the same with the OSM shoreline in cyan and OSM roads in yellow).

- **structure**: edge correlation with the render after the best shift (shift in px); **orientation**: agreement of edge directions;
- **land/water**: share of 8 m blocks where the drawing and the render agree on water vs land; **classes**: agreement of vegetation, built-up, sand and water shares;
- **invented**: built-up structure drawn where the photo is forest, water or field; **missing**: the reverse; **dark**: black blotches where the photo is not dark;
- **roads**: share of OSM road pixels that look like a road (drawing / render); **sat**: land/water and vegetation agreement with the satellite (blocks dense with edges, where buildings lean, count less).
Score: 1 structure + 2 land water + 1 class agreement + 4 invented + 2 missing + 20 dark + 0.5 road + 1 sat land water + 0.5 sat vegetation (deficits). Thresholds: photo-audit.config.json.

## Worst first

| # | Cell | Area | Score | Structure | Shift | Land/water | Classes | Invented | Missing | Dark | Roads d/r | Sat l/w | Sat veg | Reasons | Crop |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | x33_y1 | inner-ring | 3.972 | 0.40 | 0,0 | 42.5 % | 18.2 % | 0.0 % | 33.0 % | 0.0 % | 0.41/0.73 | 48.2 % | 8.3 % | water_invented, classes, missing | [crop](photo-audit/x33_y1.jpg) |
| 2 | x34_y1 | inner-ring | 3.793 | 0.56 | 4,4 | 40.1 % | 20.6 % | 0.0 % | 26.4 % | 0.0 % | 0.47/0.82 | 39.0 % | 2.3 % | water_invented, missing | [crop](photo-audit/x34_y1.jpg) |
| 3 | x31_y1 | inner-ring | 3.663 | 0.58 | 0,4 | 45.5 % | 20.4 % | 0.0 % | 33.9 % | 0.0 % | 0.62/0.90 | 49.9 % | 8.5 % | water_invented, missing | [crop](photo-audit/x31_y1.jpg) |
| 4 | x32_y1 | inner-ring | 3.546 | 0.51 | 8,8 | 45.0 % | 21.9 % | 0.0 % | 29.8 % | 0.0 % | 0.58/0.80 | 49.5 % | 9.3 % | water_invented, missing | [crop](photo-audit/x32_y1.jpg) |
| 5 | x30_y1 | inner-ring | 3.492 | 0.54 | 8,8 | 47.1 % | 22.7 % | 0.0 % | 27.2 % | 0.0 % | 0.57/0.81 | 47.3 % | 5.7 % | water_invented, missing | [crop](photo-audit/x30_y1.jpg) |
| 6 | x29_y1 | inner-ring | 3.472 | 0.46 | 4,16 | 50.4 % | 24.7 % | 0.0 % | 29.7 % | 0.0 % | 0.34/0.63 | 55.4 % | 9.1 % | missing, roads | [crop](photo-audit/x29_y1.jpg) |
| 7 | x-58_y2 | south-strip | 3.400 | 0.59 | 0,-4 | 39.3 % | 17.4 % | 0.0 % | 13.0 % | 0.0 % | - | 36.1 % | 7.9 % | water_invented, classes | [crop](photo-audit/x-58_y2.jpg) |
| 8 | x-37_y2 | inner-ring | 3.338 | 0.01 | 16,-28 | 80.9 % | 27.4 % | 2.3 % | 22.8 % | 0.0 % | 0.67/0.95 | 90.7 % | 5.2 % | structure, orientation, shift, missing | [crop](photo-audit/x-37_y2.jpg) |
| 9 | x-36_y2 | inner-ring | 3.245 | 0.12 | 12,28 | 73.7 % | 25.6 % | 0.5 % | 30.5 % | 0.0 % | 0.87/0.82 | 90.0 % | 3.7 % | structure, orientation, shift, missing | [crop](photo-audit/x-36_y2.jpg) |
| 10 | x-2_y-3 | river-forest | 3.224 | 0.43 | -32,32 | 34.0 % | 44.5 % | 0.3 % | 0.0 % | 0.0 % | - | 29.5 % | 0.0 % | orientation, shift, water_invented | [crop](photo-audit/x-2_y-3.jpg) |
| 11 | x28_y1 | inner-ring | 3.184 | 0.65 | 0,4 | 53.0 % | 24.7 % | 0.0 % | 26.3 % | 0.0 % | 0.46/0.63 | 55.0 % | 13.5 % | missing | [crop](photo-audit/x28_y1.jpg) |
| 12 | x17_y-13 | outer | 3.084 | 0.06 | 12,16 | 98.6 % | 5.9 % | 0.0 % | 36.1 % | 0.0 % | - | 98.7 % | 0.0 % | structure, orientation, classes, missing | [crop](photo-audit/x17_y-13.jpg) |
| 13 | x0_y-16 | outer | 3.014 | 0.61 | 4,0 | 49.5 % | 25.7 % | 0.0 % | 3.3 % | 0.0 % | - | 30.3 % | 0.4 % | water_invented | [crop](photo-audit/x0_y-16.jpg) |
| 14 | x-3_y-6 | river-forest | 3.006 | 0.65 | 0,-4 | 45.4 % | 30.8 % | 0.0 % | 2.7 % | 0.0 % | - | 33.2 % | 0.0 % | water_invented | [crop](photo-audit/x-3_y-6.jpg) |
| 15 | x27_y1 | inner-ring | 2.988 | 0.59 | 4,4 | 58.3 % | 29.4 % | 0.0 % | 24.0 % | 0.0 % | 0.71/0.85 | 57.0 % | 6.6 % | missing | [crop](photo-audit/x27_y1.jpg) |
| 16 | x-63_y2 | south-strip | 2.962 | 0.74 | 4,4 | 58.2 % | 18.8 % | 0.0 % | 3.4 % | 0.0 % | 0.28/0.87 | 53.4 % | 3.2 % | classes, roads | [crop](photo-audit/x-63_y2.jpg) |
| 17 | x-59_y1 | south-strip | 2.897 | 0.65 | 4,4 | 67.5 % | 13.0 % | 0.0 % | 8.3 % | 0.0 % | 0.24/0.85 | 59.0 % | 1.2 % | classes, roads | [crop](photo-audit/x-59_y1.jpg) |
| 18 | x18_y-13 | outer | 2.863 | 0.03 | -32,-16 | 96.6 % | 7.4 % | 0.0 % | 19.4 % | 0.0 % | - | 96.7 % | 0.0 % | structure, orientation, shift, classes, missing | [crop](photo-audit/x18_y-13.jpg) |
| 19 | x24_y1 | inner-ring | 2.830 | 0.74 | 4,8 | 60.2 % | 31.5 % | 0.0 % | 16.4 % | 0.0 % | 0.45/0.63 | 54.8 % | 4.5 % | missing | [crop](photo-audit/x24_y1.jpg) |
| 20 | x26_y1 | inner-ring | 2.800 | 0.66 | 4,8 | 61.0 % | 32.9 % | 0.0 % | 21.2 % | 0.0 % | 0.66/0.82 | 59.9 % | 12.0 % | missing | [crop](photo-audit/x26_y1.jpg) |
| 21 | x25_y1 | inner-ring | 2.796 | 0.64 | 4,8 | 59.3 % | 29.2 % | 0.0 % | 17.5 % | 0.0 % | 0.67/0.77 | 55.9 % | 13.3 % | missing | [crop](photo-audit/x25_y1.jpg) |
| 22 | x18_y-14 | outer | 2.784 | 0.08 | 8,0 | 100.0 % | 7.7 % | 0.0 % | 26.4 % | 0.0 % | - | 100.0 % | 0.9 % | structure, orientation, classes, missing | [crop](photo-audit/x18_y-14.jpg) |
| 23 | x0_y-12 | river-forest | 2.751 | 0.62 | 4,4 | 50.3 % | 41.3 % | 0.1 % | 0.6 % | 0.0 % | - | 29.3 % | 11.1 % | - | [crop](photo-audit/x0_y-12.jpg) |
| 24 | x-2_y1 | centro | 2.748 | 0.78 | 4,8 | 55.9 % | 48.3 % | 0.0 % | 2.4 % | 0.0 % | 0.70/0.87 | 24.7 % | 8.0 % | - | [crop](photo-audit/x-2_y1.jpg) |
| 25 | x5_y-15 | river-forest | 2.739 | 0.44 | 4,-4 | 60.6 % | 35.6 % | 0.1 % | 4.9 % | 0.0 % | - | 40.6 % | 2.6 % | - | [crop](photo-audit/x5_y-15.jpg) |
| 26 | x-62_y2 | south-strip | 2.725 | 0.86 | 4,4 | 64.3 % | 22.2 % | 0.0 % | 1.4 % | 0.0 % | 0.31/0.81 | 51.1 % | 6.6 % | roads | [crop](photo-audit/x-62_y2.jpg) |
| 27 | x-53_y3 | south-strip | 2.674 | 0.64 | 0,4 | 66.9 % | 27.3 % | 0.0 % | 13.5 % | 0.0 % | 0.52/0.92 | 64.0 % | 9.1 % | - | [crop](photo-audit/x-53_y3.jpg) |
| 28 | x-58_y3 | south-strip | 2.656 | 0.74 | 0,0 | 72.6 % | 14.0 % | 0.0 % | 13.3 % | 0.0 % | 0.10/0.65 | 78.8 % | 0.4 % | classes, roads | [crop](photo-audit/x-58_y3.jpg) |
| 29 | x-2_y-7 | river-forest | 2.654 | 0.56 | 4,4 | 55.7 % | 33.0 % | 0.0 % | 0.6 % | 0.0 % | - | 39.4 % | 4.1 % | - | [crop](photo-audit/x-2_y-7.jpg) |
| 30 | x-58_y1 | south-strip | 2.648 | 0.69 | 4,4 | 79.1 % | 20.2 % | 0.0 % | 13.7 % | 0.0 % | 0.40/0.85 | 55.4 % | 1.8 % | - | [crop](photo-audit/x-58_y1.jpg) |
| 31 | x19_y-11 | outer | 2.642 | 0.20 | 0,0 | 93.0 % | 25.0 % | 0.0 % | 11.2 % | 0.0 % | 0.10/0.80 | 92.7 % | 1.1 % | structure, orientation, roads | [crop](photo-audit/x19_y-11.jpg) |
| 32 | x-1_y1 | centro | 2.621 | 0.61 | 4,8 | 66.5 % | 41.9 % | 0.0 % | 14.7 % | 0.0 % | 0.85/0.87 | 40.7 % | 4.6 % | - | [crop](photo-audit/x-1_y1.jpg) |
| 33 | x-3_y-4 | river-forest | 2.618 | 0.78 | 4,4 | 55.6 % | 35.0 % | 0.3 % | 0.4 % | 0.0 % | - | 43.8 % | 0.0 % | - | [crop](photo-audit/x-3_y-4.jpg) |
| 34 | x-1_y-9 | river-forest | 2.615 | 0.51 | 0,-4 | 56.1 % | 39.7 % | 0.0 % | 0.9 % | 0.0 % | - | 38.4 % | 0.0 % | orientation | [crop](photo-audit/x-1_y-9.jpg) |
| 35 | x2_y-14 | river-forest | 2.612 | 0.68 | 0,-4 | 54.9 % | 44.6 % | 0.0 % | 0.4 % | 0.0 % | - | 32.7 % | 5.0 % | - | [crop](photo-audit/x2_y-14.jpg) |
| 36 | x20_y-5 | river-forest | 2.610 | 0.30 | 0,0 | 79.5 % | 28.9 % | 0.0 % | 0.8 % | 0.0 % | 0.17/0.83 | 74.8 % | 0.1 % | roads | [crop](photo-audit/x20_y-5.jpg) |
| 37 | x-55_y-11 | outer | 2.606 | 0.04 | 0,0 | 99.1 % | 15.4 % | 0.0 % | 15.4 % | 0.0 % | - | 99.1 % | 0.0 % | structure, orientation, classes, missing | [crop](photo-audit/x-55_y-11.jpg) |
| 38 | x-64_y-15 | outer | 2.605 | 0.15 | 4,8 | 93.9 % | 7.7 % | 0.0 % | 13.7 % | 0.0 % | - | 90.7 % | 0.0 % | structure, orientation, classes | [crop](photo-audit/x-64_y-15.jpg) |
| 39 | x6_y-5 | inner-ring | 2.603 | 0.83 | 0,4 | 63.1 % | 20.2 % | 0.0 % | 1.4 % | 0.0 % | 0.96/0.83 | 40.1 % | 12.0 % | - | [crop](photo-audit/x6_y-5.jpg) |
| 40 | x-52_y3 | south-strip | 2.591 | 0.34 | 4,16 | 76.9 % | 20.2 % | 0.0 % | 16.7 % | 0.0 % | 0.80/0.98 | 86.7 % | 9.6 % | missing | [crop](photo-audit/x-52_y3.jpg) |
| 41 | x2_y-15 | river-forest | 2.586 | 0.58 | 4,0 | 61.7 % | 36.0 % | 0.0 % | 3.8 % | 0.0 % | - | 39.7 % | 0.0 % | - |  |
| 42 | x0_y-11 | river-forest | 2.584 | 0.68 | 8,4 | 58.0 % | 38.5 % | 0.0 % | 0.8 % | 0.0 % | - | 38.1 % | 1.1 % | - |  |
| 43 | x3_y-4 | inner-ring | 2.539 | 0.80 | 0,0 | 68.0 % | 11.1 % | 0.0 % | 0.1 % | 0.0 % | 0.55/0.65 | 54.2 % | 0.6 % | classes | [crop](photo-audit/x3_y-4.jpg) |
| 44 | x-2_y-9 | river-forest | 2.515 | 0.36 | 0,-4 | 76.1 % | 26.3 % | 0.0 % | 6.5 % | 0.0 % | - | 60.8 % | 0.0 % | orientation | [crop](photo-audit/x-2_y-9.jpg) |
| 45 | x1_y-15 | river-forest | 2.514 | 0.41 | 0,-4 | 69.0 % | 31.7 % | 0.0 % | 2.5 % | 0.0 % | - | 51.4 % | 0.0 % | - |  |
| 46 | x26_y-7 | outer | 2.513 | 0.50 | 0,-4 | 60.7 % | 27.9 % | 0.0 % | 0.0 % | 0.0 % | 0.15/0.23 | 53.6 % | 0.0 % | - |  |
| 47 | x1_y-10 | river-forest | 2.502 | 0.82 | 4,4 | 62.8 % | 36.6 % | 0.0 % | 0.9 % | 0.0 % | 0.89/0.88 | 36.0 % | 6.8 % | - |  |
| 48 | x3_y-12 | outer | 2.483 | 0.41 | 4,-4 | 69.6 % | 23.5 % | 0.0 % | 1.0 % | 0.0 % | - | 58.4 % | 0.1 % | orientation | [crop](photo-audit/x3_y-12.jpg) |
| 49 | x-64_y1 | south-strip | 2.478 | 0.75 | 0,-4 | 64.7 % | 15.8 % | 0.0 % | 0.3 % | 0.0 % | - | 57.5 % | 0.1 % | classes | [crop](photo-audit/x-64_y1.jpg) |
| 50 | x16_y1 | inner-ring | 2.471 | 0.62 | 8,8 | 71.9 % | 32.0 % | 0.0 % | 13.1 % | 0.0 % | 0.67/0.79 | 58.1 % | 2.8 % | - |  |
| 51 | x17_y-15 | outer | 2.458 | 0.19 | 0,-4 | 99.3 % | 10.6 % | 0.0 % | 12.6 % | 0.0 % | 0.56/0.96 | 99.3 % | 4.9 % | structure, orientation, classes | [crop](photo-audit/x17_y-15.jpg) |
| 52 | x21_y1 | inner-ring | 2.450 | 0.63 | 8,8 | 70.9 % | 35.6 % | 0.0 % | 20.0 % | 0.0 % | 0.78/0.84 | 68.7 % | 3.9 % | missing | [crop](photo-audit/x21_y1.jpg) |
| 53 | x-47_y-16 | outer | 2.449 | 0.40 | 8,4 | 97.0 % | 13.9 % | 0.0 % | 15.9 % | 0.0 % | 0.01/0.95 | 95.5 % | 0.3 % | classes, missing, roads | [crop](photo-audit/x-47_y-16.jpg) |
| 54 | x-64_y-4 | river-forest | 2.445 | 0.13 | 8,20 | 97.4 % | 21.3 % | 0.0 % | 10.1 % | 0.0 % | 0.70/0.98 | 97.7 % | 0.0 % | structure, orientation | [crop](photo-audit/x-64_y-4.jpg) |
| 55 | x25_y-3 | river-forest | 2.431 | 0.28 | -4,-12 | 70.1 % | 39.5 % | 0.5 % | 0.0 % | 0.0 % | 0.27/0.12 | 72.4 % | 0.0 % | - |  |
| 56 | x17_y1 | inner-ring | 2.426 | 0.66 | 8,8 | 72.5 % | 35.6 % | 0.0 % | 19.0 % | 0.0 % | 0.84/0.87 | 64.9 % | 2.7 % | missing | [crop](photo-audit/x17_y1.jpg) |
| 57 | x28_y-6 | outer | 2.426 | 0.37 | 4,8 | 73.9 % | 20.6 % | 0.0 % | 0.0 % | 0.0 % | - | 65.0 % | 0.0 % | orientation | [crop](photo-audit/x28_y-6.jpg) |
| 58 | x22_y-8 | outer | 2.417 | 0.31 | 8,0 | 70.4 % | 38.7 % | 0.0 % | 0.0 % | 0.0 % | 0.00/0.14 | 73.1 % | 0.0 % | orientation | [crop](photo-audit/x22_y-8.jpg) |
| 59 | x23_y1 | inner-ring | 2.417 | 0.63 | 8,8 | 69.1 % | 35.7 % | 0.0 % | 13.4 % | 0.0 % | 0.71/0.81 | 63.8 % | 4.2 % | - |  |
| 60 | x-63_y-6 | outer | 2.403 | 0.32 | 0,4 | 95.5 % | 14.3 % | 0.0 % | 8.6 % | 0.0 % | 0.08/0.84 | 94.4 % | 0.5 % | classes, roads | [crop](photo-audit/x-63_y-6.jpg) |
| 61 | x-40_y-16 | outer | 2.401 | 0.03 | 4,4 | 90.1 % | 39.6 % | 0.0 % | 4.6 % | 0.0 % | - | 93.5 % | 0.0 % | structure, orientation | [crop](photo-audit/x-40_y-16.jpg) |
| 62 | x4_y-15 | river-forest | 2.378 | 0.58 | 0,0 | 65.9 % | 35.5 % | 0.0 % | 1.9 % | 0.0 % | - | 47.6 % | 2.2 % | - |  |
| 63 | x-63_y1 | south-strip | 2.370 | 0.66 | 4,4 | 82.0 % | 15.8 % | 0.0 % | 4.0 % | 0.0 % | 0.23/0.88 | 72.9 % | 1.2 % | classes, roads | [crop](photo-audit/x-63_y1.jpg) |
| 64 | x-48_y1 | south-strip | 2.367 | 0.77 | 4,4 | 69.9 % | 38.0 % | 0.0 % | 1.0 % | 0.0 % | 0.34/0.88 | 61.5 % | 5.1 % | roads | [crop](photo-audit/x-48_y1.jpg) |
| 65 | x-63_y-14 | outer | 2.363 | 0.07 | 0,4 | 99.9 % | 12.8 % | 0.0 % | 6.3 % | 0.0 % | - | 99.8 % | 0.0 % | structure, orientation, classes | [crop](photo-audit/x-63_y-14.jpg) |
| 66 | x-53_y-13 | outer | 2.354 | 0.14 | 0,-4 | 99.4 % | 10.8 % | 0.0 % | 11.3 % | 0.0 % | - | 99.3 % | 0.0 % | structure, orientation, classes | [crop](photo-audit/x-53_y-13.jpg) |
| 67 | x-60_y-1 | south-strip | 2.346 | 0.50 | 0,4 | 83.7 % | 8.8 % | 0.0 % | 5.9 % | 0.0 % | 0.31/0.96 | 83.5 % | 0.0 % | classes, roads | [crop](photo-audit/x-60_y-1.jpg) |
| 68 | x-38_y2 | inner-ring | 2.332 | 0.52 | 0,4 | 72.9 % | 20.5 % | 0.0 % | 19.5 % | 0.0 % | 0.75/0.90 | 87.8 % | 18.4 % | missing | [crop](photo-audit/x-38_y2.jpg) |
| 69 | x-64_y-1 | south-strip | 2.330 | 0.61 | 4,4 | 86.1 % | 12.2 % | 0.0 % | 5.1 % | 0.0 % | 0.03/0.90 | 86.1 % | 0.0 % | classes, roads | [crop](photo-audit/x-64_y-1.jpg) |
| 70 | x30_y-6 | outer | 2.330 | 0.63 | 0,-8 | 59.4 % | 39.6 % | 0.0 % | 0.1 % | 0.0 % | - | 58.9 % | 0.0 % | - |  |
| 71 | x8_y-11 | outer | 2.325 | 0.21 | 0,-4 | 87.6 % | 25.3 % | 0.0 % | 7.1 % | 0.0 % | - | 90.1 % | 0.0 % | structure, orientation | [crop](photo-audit/x8_y-11.jpg) |
| 72 | x20_y-15 | outer | 2.313 | 0.46 | 4,4 | 99.6 % | 6.7 % | 0.0 % | 40.3 % | 0.0 % | - | 99.9 % | 1.5 % | classes, missing | [crop](photo-audit/x20_y-15.jpg) |
| 73 | x19_y1 | inner-ring | 2.312 | 0.61 | 4,8 | 73.9 % | 32.4 % | 0.0 % | 15.7 % | 0.0 % | 0.84/0.85 | 65.6 % | 9.7 % | missing | [crop](photo-audit/x19_y1.jpg) |
| 74 | x7_y-12 | outer | 2.306 | 0.56 | 0,-4 | 67.1 % | 30.7 % | 0.0 % | 3.2 % | 0.0 % | - | 60.3 % | 1.1 % | - |  |
| 75 | x21_y-13 | outer | 2.298 | 0.70 | 8,4 | 77.6 % | 27.7 % | 0.0 % | 4.0 % | 0.0 % | 0.04/0.53 | 66.6 % | 5.5 % | roads | [crop](photo-audit/x21_y-13.jpg) |
| 76 | x-54_y3 | south-strip | 2.296 | 0.72 | 4,4 | 77.8 % | 32.2 % | 0.0 % | 13.9 % | 0.0 % | 0.81/0.90 | 63.2 % | 3.7 % | - |  |
| 77 | x1_y-14 | river-forest | 2.294 | 0.72 | 8,4 | 69.1 % | 40.0 % | 0.0 % | 0.5 % | 0.0 % | 0.55/0.53 | 39.8 % | 7.2 % | - |  |
| 78 | x28_y-7 | outer | 2.293 | 0.34 | 8,-4 | 73.8 % | 38.9 % | 0.0 % | 2.5 % | 0.0 % | - | 72.1 % | 0.0 % | - |  |
| 79 | x-35_y-4 | inner-ring | 2.285 | 0.18 | -4,-4 | 94.0 % | 32.6 % | 0.0 % | 0.8 % | 0.0 % | 0.32/0.89 | 93.6 % | 1.1 % | structure, roads | [crop](photo-audit/x-35_y-4.jpg) |
| 80 | x30_y-5 | outer | 2.283 | 0.45 | 4,4 | 72.8 % | 22.4 % | 0.0 % | 0.1 % | 0.0 % | - | 63.6 % | 0.0 % | - |  |
| 81 | x-50_y1 | south-strip | 2.282 | 0.77 | 0,4 | 74.2 % | 40.4 % | 0.0 % | 1.3 % | 0.0 % | 0.49/0.89 | 53.9 % | 3.1 % | - |  |
| 82 | x21_y-14 | outer | 2.281 | 0.81 | 4,4 | 78.4 % | 29.0 % | 0.0 % | 4.6 % | 0.0 % | 0.10/0.62 | 60.8 % | 20.7 % | roads | [crop](photo-audit/x21_y-14.jpg) |
| 83 | x-54_y-14 | outer | 2.280 | 0.22 | 0,0 | 98.0 % | 16.0 % | 0.0 % | 16.1 % | 0.0 % | - | 97.7 % | 0.0 % | structure, orientation, classes, missing | [crop](photo-audit/x-54_y-14.jpg) |
| 84 | x20_y1 | inner-ring | 2.279 | 0.65 | 4,8 | 75.4 % | 36.3 % | 0.0 % | 18.9 % | 0.0 % | 0.86/0.89 | 71.4 % | 5.6 % | missing | [crop](photo-audit/x20_y1.jpg) |
| 85 | x-6_y-6 | river-forest | 2.267 | 0.44 | 4,4 | 72.7 % | 24.8 % | 0.0 % | 0.5 % | 0.0 % | - | 66.9 % | 0.0 % | - |  |
| 86 | x-5_y-10 | outer | 2.265 | 0.19 | -4,-4 | 90.0 % | 20.5 % | 0.0 % | 0.1 % | 0.0 % | - | 84.7 % | 0.3 % | structure, orientation | [crop](photo-audit/x-5_y-10.jpg) |
| 87 | x-7_y0 | sonhos-boca | 2.261 | 0.72 | 4,0 | 75.5 % | 30.5 % | 0.0 % | 0.0 % | 0.0 % | 0.07/0.59 | 67.3 % | 1.8 % | roads | [crop](photo-audit/x-7_y0.jpg) |
| 88 | x-7_y-7 | river-forest | 2.260 | 0.03 | -28,32 | 97.6 % | 27.0 % | 0.0 % | 0.8 % | 0.0 % | - | 97.7 % | 0.0 % | structure, orientation, shift | [crop](photo-audit/x-7_y-7.jpg) |
| 89 | x6_y-15 | river-forest | 2.259 | 0.73 | 0,-4 | 71.1 % | 34.5 % | 0.0 % | 0.6 % | 0.0 % | - | 48.7 % | 0.0 % | - |  |
| 90 | x5_y-16 | river-forest | 2.250 | 0.78 | 0,-4 | 72.3 % | 32.4 % | 0.0 % | 1.1 % | 0.0 % | - | 50.3 % | 0.0 % | - |  |
| 91 | x13_y1 | inner-ring | 2.249 | 0.67 | 4,8 | 75.6 % | 34.5 % | 0.0 % | 13.7 % | 0.0 % | 0.75/0.83 | 68.0 % | 5.5 % | - |  |
| 92 | x19_y-16 | outer | 2.249 | 0.45 | 8,4 | 74.4 % | 29.5 % | 0.0 % | 3.8 % | 0.0 % | - | 61.9 % | 6.0 % | - |  |
| 93 | x-59_y-1 | south-strip | 2.245 | 0.71 | 4,4 | 87.3 % | 13.3 % | 0.0 % | 5.9 % | 0.0 % | 0.43/0.88 | 71.7 % | 0.4 % | classes | [crop](photo-audit/x-59_y-1.jpg) |
| 94 | x22_y1 | inner-ring | 2.236 | 0.64 | 4,8 | 72.8 % | 36.5 % | 0.0 % | 10.2 % | 0.0 % | 0.75/0.84 | 65.0 % | 9.0 % | - |  |
| 95 | x41_y-14 | outer | 2.234 | 0.22 | 0,-4 | 97.5 % | 18.9 % | 0.0 % | 13.8 % | 0.0 % | - | 96.7 % | 0.0 % | structure, classes | [crop](photo-audit/x41_y-14.jpg) |
| 96 | x15_y1 | inner-ring | 2.233 | 0.66 | 4,8 | 74.1 % | 36.5 % | 0.0 % | 12.4 % | 0.0 % | 0.77/0.80 | 65.9 % | 4.3 % | - |  |
| 97 | x23_y-13 | outer | 2.233 | 0.60 | 4,-4 | 69.9 % | 26.8 % | 0.0 % | 2.2 % | 0.0 % | - | 64.4 % | 0.1 % | - |  |
| 98 | x-58_y-13 | outer | 2.232 | 0.30 | 8,0 | 94.4 % | 14.4 % | 0.0 % | 9.1 % | 0.0 % | 0.27/0.52 | 94.6 % | 0.2 % | classes, roads | [crop](photo-audit/x-58_y-13.jpg) |
| 99 | x23_y-14 | outer | 2.231 | 0.23 | 0,-4 | 92.6 % | 30.4 % | 0.0 % | 13.4 % | 0.0 % | - | 92.1 % | 0.0 % | structure, orientation | [crop](photo-audit/x23_y-14.jpg) |
| 100 | x29_y-6 | outer | 2.230 | 0.61 | 0,-4 | 70.2 % | 23.5 % | 0.0 % | 0.0 % | 0.0 % | - | 63.1 % | 0.0 % | - |  |
| 101 | x14_y1 | inner-ring | 2.229 | 0.67 | 4,8 | 76.3 % | 36.5 % | 0.0 % | 15.8 % | 0.0 % | 0.67/0.77 | 72.5 % | 4.3 % | missing | [crop](photo-audit/x14_y1.jpg) |
| 102 | x18_y1 | inner-ring | 2.217 | 0.65 | 4,8 | 74.7 % | 36.7 % | 0.0 % | 12.1 % | 0.0 % | 0.92/0.91 | 63.3 % | 6.2 % | - |  |
| 103 | x-63_y-15 | outer | 2.217 | 0.20 | 0,0 | 98.4 % | 9.1 % | 0.0 % | 8.6 % | 0.0 % | - | 98.9 % | 0.0 % | structure, orientation, classes | [crop](photo-audit/x-63_y-15.jpg) |
| 104 | x31_y-12 | outer | 2.215 | 0.28 | 12,0 | 82.6 % | 31.6 % | 0.1 % | 3.3 % | 0.0 % | - | 81.9 % | 0.0 % | - |  |
| 105 | x-55_y-10 | outer | 2.214 | 0.19 | 4,0 | 96.9 % | 12.0 % | 0.0 % | 6.3 % | 0.0 % | - | 97.5 % | 0.0 % | structure, orientation, classes | [crop](photo-audit/x-55_y-10.jpg) |
| 106 | x-55_y-14 | outer | 2.213 | 0.25 | 4,4 | 98.8 % | 13.9 % | 0.0 % | 15.9 % | 0.0 % | - | 98.9 % | 0.0 % | classes, missing | [crop](photo-audit/x-55_y-14.jpg) |
| 107 | x-61_y-17 | outer | 2.209 | 0.27 | 4,-4 | 95.6 % | 12.6 % | 0.0 % | 11.9 % | 0.0 % | 0.37/0.87 | 95.6 % | 0.1 % | orientation, classes | [crop](photo-audit/x-61_y-17.jpg) |
| 108 | x23_y-7 | outer | 2.202 | 0.62 | 0,-4 | 75.0 % | 16.4 % | 0.0 % | 0.3 % | 0.0 % | 0.44/0.51 | 67.3 % | 0.0 % | classes | [crop](photo-audit/x23_y-7.jpg) |
| 109 | x-61_y1 | south-strip | 2.198 | 0.81 | 4,4 | 84.5 % | 14.7 % | 0.0 % | 1.0 % | 0.0 % | 0.25/0.89 | 79.6 % | 2.0 % | classes, roads | [crop](photo-audit/x-61_y1.jpg) |
| 110 | x29_y-7 | outer | 2.188 | 0.40 | 8,-8 | 73.2 % | 39.8 % | 0.1 % | 2.5 % | 0.0 % | - | 70.2 % | 0.0 % | - |  |
| 111 | x-5_y-1 | sonhos-boca | 2.181 | 0.82 | 0,-4 | 73.8 % | 29.1 % | 0.0 % | 0.6 % | 0.0 % | - | 56.5 % | 0.0 % | - |  |
| 112 | x-50_y-13 | outer | 2.179 | 0.37 | 0,4 | 99.3 % | 10.7 % | 0.0 % | 25.5 % | 0.0 % | - | 99.4 % | 0.0 % | classes, missing | [crop](photo-audit/x-50_y-13.jpg) |
| 113 | x-3_y-13 | outer | 2.179 | 0.22 | 8,8 | 95.4 % | 26.6 % | 0.0 % | 3.1 % | 0.0 % | 0.02/0.41 | 95.0 % | 1.3 % | structure, orientation, roads | [crop](photo-audit/x-3_y-13.jpg) |
| 114 | x4_y-12 | outer | 2.175 | 0.30 | 12,-8 | 83.9 % | 27.1 % | 0.0 % | 2.3 % | 0.0 % | - | 82.3 % | 1.3 % | orientation | [crop](photo-audit/x4_y-12.jpg) |
| 115 | x18_y-16 | outer | 2.174 | 0.52 | 0,0 | 77.7 % | 25.7 % | 0.0 % | 11.3 % | 0.0 % | - | 68.2 % | 12.1 % | - |  |
| 116 | x-10_y2 | sonhos-boca | 2.167 | 0.59 | 4,4 | 72.2 % | 36.4 % | 0.0 % | 14.3 % | 0.0 % | 0.77/0.86 | 74.0 % | 22.6 % | - |  |
| 117 | x27_y-7 | outer | 2.164 | 0.62 | 0,-8 | 64.7 % | 36.8 % | 0.0 % | 0.1 % | 0.0 % | - | 67.7 % | 0.0 % | - |  |
| 118 | x22_y-10 | outer | 2.162 | 0.24 | 8,0 | 88.3 % | 32.6 % | 0.0 % | 6.4 % | 0.0 % | - | 89.6 % | 0.0 % | structure, orientation | [crop](photo-audit/x22_y-10.jpg) |
| 119 | x-1_y-7 | river-forest | 2.161 | 0.28 | 4,0 | 85.2 % | 26.9 % | 0.4 % | 0.0 % | 0.0 % | - | 82.4 % | 0.2 % | orientation, roofs_no_road | [crop](photo-audit/x-1_y-7.jpg) |
| 120 | x-61_y-1 | south-strip | 2.159 | 0.77 | 0,0 | 91.0 % | 9.0 % | 0.0 % | 2.5 % | 0.0 % | 0.11/0.92 | 88.7 % | 0.2 % | classes, roads | [crop](photo-audit/x-61_y-1.jpg) |
| 121 | x11_y1 | inner-ring | 2.157 | 0.77 | 0,4 | 76.6 % | 38.0 % | 0.0 % | 9.4 % | 0.0 % | 0.73/0.88 | 68.1 % | 2.7 % | - |  |
| 122 | x-57_y3 | south-strip | 2.156 | 0.66 | 8,8 | 79.6 % | 22.4 % | 0.0 % | 6.0 % | 0.0 % | 0.57/0.85 | 77.4 % | 3.1 % | - |  |
| 123 | x-1_y-4 | river-forest | 2.154 | 0.11 | -4,8 | 95.6 % | 24.9 % | 0.0 % | 0.0 % | 0.0 % | - | 95.7 % | 0.0 % | structure, orientation | [crop](photo-audit/x-1_y-4.jpg) |
| 124 | x0_y-9 | river-forest | 2.153 | 0.71 | 4,4 | 70.5 % | 36.8 % | 0.0 % | 1.3 % | 0.0 % | 0.55/0.73 | 58.7 % | 20.5 % | - |  |
| 125 | x12_y1 | inner-ring | 2.152 | 0.62 | 4,8 | 76.3 % | 38.1 % | 0.0 % | 11.1 % | 0.0 % | 0.79/0.85 | 66.3 % | 5.7 % | - |  |
| 126 | x20_y-8 | outer | 2.151 | 0.36 | 0,0 | 84.8 % | 30.3 % | 0.0 % | 0.0 % | 0.0 % | 0.12/0.45 | 80.1 % | 0.0 % | roads | [crop](photo-audit/x20_y-8.jpg) |
| 127 | x3_y-13 | river-forest | 2.151 | 0.41 | 20,8 | 79.9 % | 29.2 % | 0.0 % | 2.8 % | 0.0 % | - | 70.5 % | 0.1 % | - |  |
| 128 | x-56_y-8 | outer | 2.147 | 0.49 | 0,-4 | 95.3 % | 15.1 % | 0.0 % | 12.9 % | 0.0 % | 0.11/0.89 | 94.7 % | 2.0 % | classes, roads | [crop](photo-audit/x-56_y-8.jpg) |
| 129 | x-47_y-13 | outer | 2.147 | 0.17 | 8,4 | 95.7 % | 23.9 % | 0.0 % | 4.6 % | 0.0 % | - | 95.8 % | 0.0 % | structure, orientation | [crop](photo-audit/x-47_y-13.jpg) |
| 130 | x-59_y-11 | outer | 2.146 | 0.46 | 4,4 | 95.2 % | 10.6 % | 0.0 % | 8.9 % | 0.0 % | 0.29/0.92 | 92.4 % | 0.2 % | classes, roads | [crop](photo-audit/x-59_y-11.jpg) |
| 131 | x-64_y0 | south-strip | 2.146 | 0.31 | 0,-4 | 92.6 % | 12.7 % | 0.0 % | 7.4 % | 0.0 % | - | 89.7 % | 0.0 % | classes | [crop](photo-audit/x-64_y0.jpg) |
| 132 | x-41_y-17 | outer | 2.144 | 0.29 | 8,4 | 88.7 % | 20.5 % | 0.0 % | 5.1 % | 0.0 % | - | 89.3 % | 0.0 % | orientation | [crop](photo-audit/x-41_y-17.jpg) |
| 133 | x41_y-13 | outer | 2.140 | 0.28 | 4,8 | 95.9 % | 14.4 % | 0.0 % | 7.0 % | 0.0 % | - | 88.7 % | 0.2 % | orientation, classes | [crop](photo-audit/x41_y-13.jpg) |
| 134 | x-58_y0 | south-strip | 2.126 | 0.78 | 4,4 | 85.7 % | 29.6 % | 0.0 % | 0.9 % | 0.0 % | 0.52/0.86 | 53.6 % | 3.2 % | - |  |
| 135 | x-3_y-1 | centro | 2.126 | 0.85 | 0,8 | 69.5 % | 50.8 % | 0.0 % | 1.4 % | 0.0 % | 0.57/0.72 | 51.7 % | 12.2 % | - |  |
| 136 | x18_y-11 | outer | 2.125 | 0.34 | 4,4 | 98.8 % | 24.1 % | 0.0 % | 7.5 % | 0.0 % | 0.06/0.76 | 98.1 % | 0.3 % | roads | [crop](photo-audit/x18_y-11.jpg) |
| 137 | x-62_y-13 | outer | 2.119 | 0.22 | 8,-4 | 98.2 % | 12.1 % | 0.0 % | 6.8 % | 0.0 % | - | 98.5 % | 0.0 % | structure, orientation, classes | [crop](photo-audit/x-62_y-13.jpg) |
| 138 | x-50_y-12 | outer | 2.114 | 0.30 | 4,4 | 97.7 % | 13.7 % | 0.0 % | 14.4 % | 0.0 % | - | 97.3 % | 0.0 % | classes | [crop](photo-audit/x-50_y-12.jpg) |
| 139 | x-63_y0 | south-strip | 2.108 | 0.36 | 4,8 | 94.7 % | 22.5 % | 0.0 % | 5.9 % | 0.0 % | 0.34/0.90 | 93.1 % | 3.4 % | roads | [crop](photo-audit/x-63_y0.jpg) |
| 140 | x-3_y-2 | sonhos-boca | 2.107 | 0.69 | 4,4 | 73.2 % | 35.2 % | 0.0 % | 0.0 % | 0.0 % | 0.88/0.94 | 58.1 % | 5.4 % | - |  |
| 141 | x-60_y0 | south-strip | 2.105 | 0.46 | 4,4 | 92.2 % | 13.4 % | 0.0 % | 5.5 % | 0.0 % | 0.35/0.92 | 89.4 % | 0.3 % | classes, roads | [crop](photo-audit/x-60_y0.jpg) |
| 142 | x-3_y-11 | outer | 2.098 | 0.22 | 0,4 | 92.4 % | 22.2 % | 0.0 % | 0.5 % | 0.0 % | - | 90.0 % | 0.0 % | structure, orientation | [crop](photo-audit/x-3_y-11.jpg) |
| 143 | x11_y-4 | inner-ring | 2.092 | 0.44 | 0,-12 | 84.6 % | 29.8 % | 0.0 % | 0.4 % | 0.0 % | 0.10/0.56 | 78.1 % | 0.3 % | roads | [crop](photo-audit/x11_y-4.jpg) |
| 144 | x19_y-14 | outer | 2.092 | 0.29 | 0,0 | 98.2 % | 8.8 % | 0.0 % | 11.0 % | 0.0 % | - | 97.9 % | 3.3 % | classes | [crop](photo-audit/x19_y-14.jpg) |
| 145 | x4_y-16 | river-forest | 2.079 | 0.69 | 0,-4 | 75.2 % | 36.5 % | 0.1 % | 0.6 % | 0.0 % | - | 55.5 % | 2.9 % | - |  |
| 146 | x-48_y-12 | outer | 2.076 | 0.24 | 8,0 | 95.0 % | 19.2 % | 0.0 % | 4.6 % | 0.0 % | - | 94.0 % | 0.0 % | structure, classes | [crop](photo-audit/x-48_y-12.jpg) |
| 147 | x3_y-15 | river-forest | 2.075 | 0.58 | 0,-4 | 76.4 % | 29.6 % | 0.0 % | 0.6 % | 0.0 % | - | 61.3 % | 0.1 % | - |  |
| 148 | x-51_y-11 | outer | 2.075 | 0.22 | 12,0 | 99.7 % | 12.5 % | 0.0 % | 6.6 % | 0.0 % | - | 99.9 % | 0.0 % | structure, classes | [crop](photo-audit/x-51_y-11.jpg) |
| 149 | x33_y-6 | outer | 2.075 | 0.24 | 4,-4 | 95.7 % | 26.4 % | 0.0 % | 10.1 % | 0.0 % | - | 95.9 % | 0.0 % | structure | [crop](photo-audit/x33_y-6.jpg) |
| 150 | x19_y-15 | outer | 2.073 | 0.36 | 4,4 | 100.0 % | 9.6 % | 0.0 % | 20.4 % | 0.0 % | - | 100.0 % | 3.9 % | classes, missing | [crop](photo-audit/x19_y-15.jpg) |
| 151 | x1_y-11 | river-forest | 2.063 | 0.66 | 4,4 | 77.0 % | 30.1 % | 0.0 % | 0.8 % | 0.0 % | - | 61.1 % | 0.0 % | - |  |
| 152 | x-63_y-8 | outer | 2.062 | 0.66 | 0,-4 | 96.0 % | 11.5 % | 0.0 % | 4.5 % | 0.0 % | 0.04/0.95 | 94.8 % | 0.0 % | classes, roads | [crop](photo-audit/x-63_y-8.jpg) |
| 153 | x22_y-12 | outer | 2.058 | 0.35 | 4,8 | 86.8 % | 24.6 % | 0.0 % | 4.1 % | 0.0 % | - | 84.5 % | 0.1 % | - |  |
| 154 | x-64_y-17 | outer | 2.058 | 0.42 | 0,0 | 95.3 % | 5.2 % | 0.0 % | 13.1 % | 0.0 % | - | 90.7 % | 0.0 % | classes | [crop](photo-audit/x-64_y-17.jpg) |
| 155 | x34_y-13 | outer | 2.053 | 0.15 | 0,0 | 97.6 % | 30.9 % | 0.0 % | 3.4 % | 0.0 % | - | 96.1 % | 0.0 % | structure, orientation | [crop](photo-audit/x34_y-13.jpg) |
| 156 | x-4_y0 | centro | 2.051 | 0.77 | 4,4 | 74.9 % | 45.9 % | 0.0 % | 1.7 % | 0.0 % | 0.74/0.83 | 38.0 % | 37.8 % | - |  |
| 157 | x18_y-15 | outer | 2.045 | 0.29 | -4,0 | 99.3 % | 12.9 % | 0.0 % | 13.8 % | 0.0 % | - | 99.4 % | 6.7 % | classes | [crop](photo-audit/x18_y-15.jpg) |
| 158 | x-22_y-9 | outer | 2.044 | 0.12 | 0,-4 | 94.7 % | 37.0 % | 0.0 % | 0.4 % | 0.0 % | - | 95.2 % | 0.0 % | structure, orientation | [crop](photo-audit/x-22_y-9.jpg) |
| 159 | x40_y-13 | outer | 2.042 | 0.43 | 0,4 | 91.1 % | 13.2 % | 0.0 % | 8.9 % | 0.0 % | - | 82.7 % | 0.0 % | classes | [crop](photo-audit/x40_y-13.jpg) |
| 160 | x16_y-13 | outer | 2.041 | 0.42 | 4,12 | 99.3 % | 18.3 % | 0.0 % | 21.7 % | 0.0 % | 0.44/0.76 | 98.7 % | 9.3 % | classes, missing | [crop](photo-audit/x16_y-13.jpg) |
| 161 | x9_y-13 | outer | 2.041 | 0.60 | 8,4 | 82.5 % | 29.0 % | 0.0 % | 3.8 % | 0.0 % | 0.04/0.36 | 75.5 % | 0.4 % | roads | [crop](photo-audit/x9_y-13.jpg) |
| 162 | x-50_y-10 | outer | 2.040 | 0.22 | 8,0 | 96.8 % | 17.4 % | 0.0 % | 2.8 % | 0.0 % | - | 97.2 % | 0.0 % | structure, classes | [crop](photo-audit/x-50_y-10.jpg) |
| 163 | x-39_y-10 | outer | 2.040 | 0.08 | 4,-4 | 97.1 % | 38.8 % | 0.0 % | 0.1 % | 0.0 % | - | 97.1 % | 0.0 % | structure, orientation | [crop](photo-audit/x-39_y-10.jpg) |
| 164 | x-42_y-17 | outer | 2.036 | 0.08 | 4,-4 | 99.1 % | 36.1 % | 0.0 % | 1.9 % | 0.0 % | - | 99.1 % | 0.0 % | structure, orientation | [crop](photo-audit/x-42_y-17.jpg) |
| 165 | x-59_y0 | south-strip | 2.034 | 0.37 | 4,4 | 91.0 % | 12.2 % | 0.0 % | 4.1 % | 0.0 % | - | 87.4 % | 0.0 % | classes | [crop](photo-audit/x-59_y0.jpg) |
| 166 | x-62_y0 | south-strip | 2.034 | 0.59 | 4,4 | 91.3 % | 12.6 % | 0.0 % | 1.1 % | 0.0 % | 0.20/0.91 | 88.4 % | 0.8 % | classes, roads | [crop](photo-audit/x-62_y0.jpg) |
| 167 | x-62_y1 | south-strip | 2.033 | 0.72 | 0,-4 | 91.2 % | 15.4 % | 0.0 % | 1.3 % | 0.0 % | 0.11/0.89 | 89.7 % | 1.2 % | classes, roads | [crop](photo-audit/x-62_y1.jpg) |
| 168 | x5_y-12 | outer | 2.032 | 0.25 | 4,4 | 93.5 % | 18.5 % | 0.0 % | 0.8 % | 0.0 % | - | 92.4 % | 0.8 % | orientation, classes | [crop](photo-audit/x5_y-12.jpg) |
| 169 | x-5_y2 | sonhos-boca | 2.032 | 0.70 | 4,4 | 79.6 % | 31.4 % | 0.0 % | 11.9 % | 0.0 % | 0.72/0.89 | 86.1 % | 4.5 % | - |  |
| 170 | x-39_y-17 | outer | 2.031 | 0.13 | 4,0 | 96.1 % | 36.2 % | 0.0 % | 1.7 % | 0.0 % | - | 96.2 % | 0.0 % | structure, orientation | [crop](photo-audit/x-39_y-17.jpg) |
| 171 | x-53_y-9 | outer | 2.027 | 0.24 | 0,0 | 99.4 % | 12.3 % | 0.0 % | 5.6 % | 0.0 % | - | 99.4 % | 0.0 % | structure, orientation, classes | [crop](photo-audit/x-53_y-9.jpg) |
| 172 | x-51_y-13 | outer | 2.027 | 0.35 | 8,0 | 99.3 % | 11.6 % | 0.0 % | 16.6 % | 0.0 % | - | 99.9 % | 0.0 % | classes, missing | [crop](photo-audit/x-51_y-13.jpg) |
| 173 | x20_y-12 | outer | 2.026 | 0.30 | 8,0 | 91.0 % | 27.4 % | 0.1 % | 5.6 % | 0.0 % | - | 89.4 % | 0.3 % | - |  |
| 174 | x-37_y-12 | outer | 2.025 | 0.07 | 0,-4 | 96.7 % | 43.8 % | 0.0 % | 0.1 % | 0.0 % | - | 96.3 % | 0.1 % | structure, orientation | [crop](photo-audit/x-37_y-12.jpg) |
| 175 | x-5_y1 | sonhos-boca | 2.025 | 0.81 | 4,4 | 82.4 % | 52.5 % | 0.0 % | 0.5 % | 0.0 % | 0.74/0.89 | 37.2 % | 2.8 % | - |  |
| 176 | x21_y-16 | outer | 2.024 | 0.62 | 4,4 | 97.5 % | 15.2 % | 0.0 % | 22.1 % | 0.0 % | 0.37/0.74 | 96.8 % | 6.2 % | classes, missing | [crop](photo-audit/x21_y-16.jpg) |
| 177 | x21_y-15 | outer | 2.020 | 0.73 | 0,-4 | 91.8 % | 21.9 % | 0.1 % | 26.5 % | 0.0 % | 0.00/0.58 | 87.2 % | 17.7 % | missing | [crop](photo-audit/x21_y-15.jpg) |
| 178 | x39_y-17 | outer | 2.017 | 0.66 | 8,4 | 90.7 % | 20.2 % | 0.0 % | 3.1 % | 0.0 % | 0.21/0.78 | 80.7 % | 0.2 % | roads | [crop](photo-audit/x39_y-17.jpg) |
| 179 | x-59_y-12 | outer | 2.017 | 0.48 | 4,0 | 98.3 % | 15.1 % | 0.0 % | 9.3 % | 0.0 % | 0.05/0.91 | 98.5 % | 5.8 % | classes, roads | [crop](photo-audit/x-59_y-12.jpg) |
| 180 | x-38_y-14 | outer | 2.015 | 0.22 | -4,-4 | 90.4 % | 40.9 % | 0.0 % | 0.6 % | 0.0 % | - | 84.9 % | 0.0 % | structure, orientation | [crop](photo-audit/x-38_y-14.jpg) |
| 181 | x-46_y-16 | outer | 2.014 | 0.38 | 0,0 | 95.1 % | 13.6 % | 0.0 % | 12.5 % | 0.0 % | 0.22/0.92 | 94.6 % | 0.0 % | classes | [crop](photo-audit/x-46_y-16.jpg) |
| 182 | x-5_y-9 | outer | 2.003 | 0.37 | 12,12 | 86.5 % | 24.5 % | 0.0 % | 2.2 % | 0.0 % | - | 82.0 % | 0.3 % | - |  |
| 183 | x-61_y-6 | outer | 1.998 | 0.44 | 4,8 | 95.2 % | 15.7 % | 0.0 % | 8.0 % | 0.0 % | 0.47/0.89 | 93.8 % | 0.3 % | classes | [crop](photo-audit/x-61_y-6.jpg) |
| 184 | x-3_y-12 | outer | 1.993 | 0.16 | 0,-4 | 99.7 % | 23.7 % | 0.0 % | 1.5 % | 0.0 % | - | 99.4 % | 0.1 % | structure, orientation | [crop](photo-audit/x-3_y-12.jpg) |
| 185 | x-60_y-2 | south-strip | 1.992 | 0.64 | 0,4 | 93.7 % | 12.6 % | 0.0 % | 1.9 % | 0.0 % | 0.16/0.93 | 93.1 % | 0.1 % | classes, roads | [crop](photo-audit/x-60_y-2.jpg) |
| 186 | x-37_y-9 | outer | 1.991 | 0.20 | 8,4 | 94.3 % | 33.3 % | 0.0 % | 2.9 % | 0.0 % | - | 93.9 % | 0.3 % | structure, orientation | [crop](photo-audit/x-37_y-9.jpg) |
| 187 | x21_y-8 | outer | 1.989 | 0.61 | 4,-4 | 73.4 % | 40.4 % | 0.0 % | 0.1 % | 0.0 % | 0.54/0.64 | 69.2 % | 0.2 % | - |  |
| 188 | x40_y-12 | outer | 1.988 | 0.79 | 4,4 | 91.1 % | 12.5 % | 0.0 % | 9.3 % | 0.0 % | - | 74.6 % | 1.1 % | classes | [crop](photo-audit/x40_y-12.jpg) |
| 189 | x22_y-9 | outer | 1.987 | 0.30 | 0,-4 | 84.6 % | 36.5 % | 0.1 % | 0.5 % | 0.0 % | - | 87.7 % | 0.0 % | - |  |
| 190 | x-43_y-15 | outer | 1.986 | 0.14 | 4,-4 | 98.6 % | 34.4 % | 0.0 % | 3.7 % | 0.0 % | - | 99.2 % | 0.0 % | structure, orientation | [crop](photo-audit/x-43_y-15.jpg) |
| 191 | x-35_y-13 | outer | 1.985 | 0.20 | 0,4 | 96.2 % | 26.3 % | 0.0 % | 2.2 % | 0.0 % | 0.43/0.44 | 96.3 % | 0.2 % | structure, orientation | [crop](photo-audit/x-35_y-13.jpg) |
| 192 | x16_y-4 | inner-ring | 1.984 | 0.39 | 4,0 | 78.0 % | 41.1 % | 0.0 % | 0.0 % | 0.0 % | 0.11/0.38 | 77.5 % | 0.0 % | - |  |
| 193 | x0_y-7 | outer | 1.984 | 0.29 | 8,4 | 90.6 % | 23.2 % | 0.3 % | 0.0 % | 0.0 % | - | 89.6 % | 0.1 % | orientation, roofs_no_road | [crop](photo-audit/x0_y-7.jpg) |
| 194 | x-64_y-3 | south-strip | 1.982 | 0.42 | 0,-4 | 95.1 % | 20.5 % | 0.0 % | 2.0 % | 0.0 % | 0.15/0.83 | 94.5 % | 0.3 % | roads | [crop](photo-audit/x-64_y-3.jpg) |
| 195 | x34_y-5 | outer | 1.982 | 0.34 | 8,-4 | 94.6 % | 19.4 % | 0.0 % | 8.0 % | 0.0 % | - | 91.3 % | 0.0 % | classes | [crop](photo-audit/x34_y-5.jpg) |
| 196 | x19_y-9 | outer | 1.981 | 0.49 | 0,-4 | 74.6 % | 32.0 % | 0.0 % | 0.3 % | 0.0 % | 0.23/0.17 | 72.2 % | 0.0 % | - |  |
| 197 | x-57_y2 | south-strip | 1.980 | 0.74 | 4,8 | 84.3 % | 39.4 % | 0.0 % | 3.1 % | 0.0 % | 0.67/0.90 | 59.1 % | 5.0 % | - |  |
| 198 | x-34_y-10 | outer | 1.980 | 0.39 | 0,-4 | 82.0 % | 37.0 % | 0.4 % | 0.9 % | 0.0 % | 0.49/0.61 | 83.1 % | 0.4 % | - |  |
| 199 | x-58_y-11 | outer | 1.980 | 0.65 | 8,-4 | 98.8 % | 9.6 % | 0.0 % | 3.7 % | 0.0 % | 0.03/0.96 | 98.7 % | 0.1 % | classes, roads | [crop](photo-audit/x-58_y-11.jpg) |
| 200 | x-40_y-15 | outer | 1.979 | 0.16 | 0,-8 | 94.3 % | 38.9 % | 0.1 % | 0.5 % | 0.0 % | - | 93.9 % | 0.0 % | structure, orientation | [crop](photo-audit/x-40_y-15.jpg) |
| 201 | x-64_y-14 | outer | 1.978 | 0.37 | 0,-8 | 96.7 % | 9.8 % | 0.0 % | 9.1 % | 0.0 % | 0.51/0.36 | 93.5 % | 0.1 % | classes | [crop](photo-audit/x-64_y-14.jpg) |
| 202 | x23_y-2 | river-forest | 1.976 | 0.14 | 8,0 | 95.7 % | 35.6 % | 0.1 % | 0.0 % | 0.0 % | - | 98.3 % | 0.0 % | structure, orientation | [crop](photo-audit/x23_y-2.jpg) |
| 203 | x-60_y-5 | outer | 1.973 | 0.80 | 4,4 | 96.4 % | 13.0 % | 0.0 % | 3.3 % | 0.0 % | 0.07/0.89 | 93.9 % | 1.1 % | classes, roads | [crop](photo-audit/x-60_y-5.jpg) |
| 204 | x-62_y-8 | outer | 1.973 | 0.43 | 4,8 | 96.5 % | 16.0 % | 0.0 % | 7.8 % | 0.0 % | 0.34/0.81 | 96.3 % | 0.9 % | classes, roads | [crop](photo-audit/x-62_y-8.jpg) |
| 205 | x-41_y-12 | outer | 1.972 | 0.10 | -20,-8 | 99.7 % | 36.0 % | 0.1 % | 0.5 % | 0.0 % | - | 99.7 % | 0.0 % | structure, orientation | [crop](photo-audit/x-41_y-12.jpg) |
| 206 | x-63_y-10 | outer | 1.962 | 0.72 | 4,4 | 100.0 % | 10.8 % | 0.0 % | 7.8 % | 0.0 % | 0.05/0.88 | 100.0 % | 0.2 % | classes, roads | [crop](photo-audit/x-63_y-10.jpg) |
| 207 | x-56_y-6 | outer | 1.960 | 0.88 | 4,4 | 94.4 % | 12.4 % | 0.0 % | 0.6 % | 0.0 % | 0.32/0.92 | 82.9 % | 2.4 % | classes, roads | [crop](photo-audit/x-56_y-6.jpg) |
| 208 | x-56_y-14 | outer | 1.951 | 0.29 | 4,0 | 99.4 % | 17.6 % | 0.0 % | 9.4 % | 0.0 % | - | 99.4 % | 0.0 % | classes | [crop](photo-audit/x-56_y-14.jpg) |
| 209 | x-52_y-13 | outer | 1.950 | 0.34 | 4,0 | 99.5 % | 11.8 % | 0.0 % | 12.2 % | 0.0 % | - | 99.7 % | 0.0 % | classes | [crop](photo-audit/x-52_y-13.jpg) |
| 210 | x25_y-16 | outer | 1.948 | 0.69 | 4,4 | 88.6 % | 19.4 % | 0.0 % | 0.3 % | 0.0 % | 0.01/0.39 | 77.6 % | 0.7 % | classes, roads | [crop](photo-audit/x25_y-16.jpg) |
| 211 | x-60_y-12 | outer | 1.945 | 0.84 | 4,4 | 99.6 % | 11.4 % | 0.0 % | 6.8 % | 0.0 % | 0.00/0.88 | 99.9 % | 4.9 % | classes, roads | [crop](photo-audit/x-60_y-12.jpg) |
| 212 | x-31_y-10 | outer | 1.944 | 0.05 | -4,0 | 99.3 % | 47.4 % | 0.0 % | 0.0 % | 0.0 % | - | 99.0 % | 0.0 % | structure, orientation | [crop](photo-audit/x-31_y-10.jpg) |
| 213 | x-28_y-8 | outer | 1.943 | 0.05 | -4,8 | 99.1 % | 48.0 % | 0.0 % | 0.1 % | 0.0 % | - | 99.4 % | 0.0 % | structure, orientation | [crop](photo-audit/x-28_y-8.jpg) |
| 214 | x24_y-7 | outer | 1.942 | 0.53 | 4,4 | 82.6 % | 18.4 % | 0.0 % | 0.3 % | 0.0 % | 0.20/0.29 | 77.1 % | 0.0 % | classes | [crop](photo-audit/x24_y-7.jpg) |
| 215 | x36_y-15 | outer | 1.941 | 0.19 | 8,4 | 99.3 % | 27.0 % | 0.0 % | 3.8 % | 0.0 % | - | 99.2 % | 0.0 % | structure, orientation | [crop](photo-audit/x36_y-15.jpg) |
| 216 | x-46_y-11 | outer | 1.938 | 0.11 | 8,0 | 99.9 % | 36.5 % | 0.0 % | 0.8 % | 0.0 % | - | 99.6 % | 0.0 % | structure, orientation | [crop](photo-audit/x-46_y-11.jpg) |
| 217 | x-43_y-14 | outer | 1.936 | 0.17 | 0,-4 | 99.6 % | 30.8 % | 0.0 % | 3.4 % | 0.0 % | - | 99.5 % | 0.0 % | structure, orientation | [crop](photo-audit/x-43_y-14.jpg) |
| 218 | x-59_y2 | south-strip | 1.935 | 0.76 | 4,4 | 87.0 % | 27.6 % | 0.0 % | 3.2 % | 0.0 % | 0.39/0.76 | 76.6 % | 6.3 % | - |  |
| 219 | x-37_y-13 | outer | 1.934 | 0.11 | 8,0 | 99.4 % | 38.3 % | 0.0 % | 0.5 % | 0.0 % | - | 99.3 % | 0.0 % | structure, orientation | [crop](photo-audit/x-37_y-13.jpg) |
| 220 | x-61_y0 | south-strip | 1.932 | 0.77 | 4,4 | 94.8 % | 12.2 % | 0.0 % | 1.9 % | 0.0 % | 0.21/0.92 | 94.1 % | 0.3 % | classes, roads | [crop](photo-audit/x-61_y0.jpg) |
| 221 | x7_y-15 | outer | 1.931 | 0.78 | 0,0 | 82.0 % | 31.1 % | 0.0 % | 0.9 % | 0.0 % | - | 63.6 % | 0.0 % | - |  |
| 222 | x15_y-11 | outer | 1.929 | 0.76 | 4,4 | 89.0 % | 23.7 % | 0.0 % | 3.4 % | 0.0 % | 0.45/0.74 | 71.6 % | 10.9 % | - |  |
| 223 | x-50_y-7 | outer | 1.927 | 0.21 | 4,4 | 96.2 % | 27.3 % | 0.0 % | 0.3 % | 0.0 % | - | 95.9 % | 0.0 % | structure, orientation | [crop](photo-audit/x-50_y-7.jpg) |
| 224 | x-62_y-2 | south-strip | 1.924 | 0.72 | 4,4 | 92.4 % | 14.1 % | 0.0 % | 0.9 % | 0.0 % | 0.31/0.91 | 90.2 % | 0.4 % | classes, roads | [crop](photo-audit/x-62_y-2.jpg) |
| 225 | x-1_y-16 | outer | 1.923 | 0.72 | 0,-4 | 87.5 % | 24.2 % | 0.0 % | 0.4 % | 0.0 % | 0.31/0.67 | 75.8 % | 3.8 % | roads | [crop](photo-audit/x-1_y-16.jpg) |
| 226 | x-63_y-17 | outer | 1.922 | 0.35 | 0,0 | 96.1 % | 11.0 % | 0.0 % | 5.6 % | 0.0 % | - | 95.5 % | 0.2 % | classes | [crop](photo-audit/x-63_y-17.jpg) |
| 227 | x24_y-15 | outer | 1.922 | 0.61 | 4,4 | 82.2 % | 21.8 % | 0.0 % | 1.1 % | 0.0 % | - | 72.9 % | 2.0 % | - |  |
| 228 | x6_y-16 | river-forest | 1.921 | 0.57 | 8,4 | 81.6 % | 29.6 % | 0.5 % | 1.8 % | 0.0 % | - | 70.5 % | 0.5 % | - |  |
| 229 | x-62_y-6 | outer | 1.919 | 0.48 | 4,4 | 99.1 % | 14.9 % | 0.0 % | 7.8 % | 0.0 % | 0.19/0.87 | 97.0 % | 0.7 % | classes, roads | [crop](photo-audit/x-62_y-6.jpg) |
| 230 | x-47_y-17 | outer | 1.918 | 0.69 | 8,4 | 98.9 % | 11.8 % | 0.0 % | 6.4 % | 0.0 % | 0.06/0.81 | 99.0 % | 0.0 % | classes, roads | [crop](photo-audit/x-47_y-17.jpg) |
| 231 | x31_y-6 | outer | 1.917 | 0.38 | 4,4 | 80.1 % | 40.8 % | 0.1 % | 0.9 % | 0.0 % | - | 84.0 % | 0.0 % | - |  |
| 232 | x-62_y-10 | outer | 1.915 | 0.50 | 8,8 | 99.5 % | 9.1 % | 0.0 % | 4.7 % | 0.0 % | 0.07/0.86 | 98.8 % | 0.5 % | classes, roads | [crop](photo-audit/x-62_y-10.jpg) |
| 233 | x25_y-7 | outer | 1.913 | 0.45 | 0,-4 | 84.7 % | 22.1 % | 0.0 % | 0.0 % | 0.0 % | 0.26/0.31 | 79.9 % | 0.0 % | - |  |
| 234 | x-36_y-17 | outer | 1.913 | 0.32 | 4,-4 | 93.4 % | 32.0 % | 0.0 % | 5.4 % | 0.0 % | 0.59/0.68 | 91.2 % | 0.8 % | - |  |
| 235 | x-29_y-17 | outer | 1.913 | 0.34 | 16,-8 | 92.3 % | 31.0 % | 0.0 % | 2.5 % | 0.0 % | 0.61/0.82 | 90.5 % | 0.3 % | - |  |
| 236 | x24_y-13 | outer | 1.912 | 0.82 | 0,-4 | 78.7 % | 26.5 % | 0.0 % | 0.4 % | 0.0 % | - | 75.7 % | 0.0 % | - |  |
| 237 | x-64_y-10 | outer | 1.911 | 0.46 | 4,4 | 98.7 % | 12.0 % | 0.0 % | 4.1 % | 0.0 % | 0.16/0.85 | 99.0 % | 2.4 % | classes, roads | [crop](photo-audit/x-64_y-10.jpg) |
| 238 | x10_y-12 | outer | 1.910 | 0.32 | 0,0 | 93.5 % | 20.2 % | 0.0 % | 1.9 % | 0.0 % | - | 91.9 % | 0.3 % | - |  |
| 239 | x-49_y-17 | outer | 1.909 | 0.47 | 4,4 | 98.9 % | 11.2 % | 0.0 % | 2.2 % | 0.0 % | 0.01/0.80 | 99.2 % | 0.0 % | classes, roads | [crop](photo-audit/x-49_y-17.jpg) |
| 240 | x-60_y-11 | outer | 1.909 | 0.39 | 4,4 | 95.9 % | 14.2 % | 0.0 % | 10.5 % | 0.0 % | 0.00/0.91 | 95.8 % | 1.7 % | classes | [crop](photo-audit/x-60_y-11.jpg) |
| 241 | x-27_y-11 | outer | 1.907 | 0.11 | 8,-4 | 98.4 % | 41.8 % | 0.0 % | 0.5 % | 0.0 % | - | 98.9 % | 0.0 % | structure, orientation | [crop](photo-audit/x-27_y-11.jpg) |
| 242 | x-9_y2 | sonhos-boca | 1.906 | 0.66 | 8,4 | 79.2 % | 46.4 % | 0.0 % | 12.8 % | 0.0 % | 0.84/0.91 | 77.9 % | 11.2 % | - |  |
| 243 | x-30_y-9 | outer | 1.906 | 0.10 | 4,0 | 99.1 % | 42.5 % | 0.0 % | 0.4 % | 0.0 % | - | 99.1 % | 0.0 % | structure, orientation | [crop](photo-audit/x-30_y-9.jpg) |
| 244 | x28_y-11 | outer | 1.905 | 0.69 | 0,-8 | 76.3 % | 30.8 % | 0.0 % | 0.1 % | 0.0 % | - | 76.4 % | 0.0 % | - |  |
| 245 | x-60_y-10 | outer | 1.904 | 0.28 | 4,0 | 99.7 % | 9.1 % | 0.0 % | 2.5 % | 0.0 % | - | 99.8 % | 0.0 % | classes | [crop](photo-audit/x-60_y-10.jpg) |
| 246 | x-52_y-3 | south-strip | 1.902 | 0.71 | 0,0 | 83.4 % | 30.4 % | 0.1 % | 1.0 % | 0.0 % | 0.52/0.64 | 71.0 % | 0.4 % | - |  |
| 247 | x20_y-9 | outer | 1.902 | 0.22 | 0,-4 | 91.2 % | 42.2 % | 0.0 % | 0.1 % | 0.0 % | - | 91.5 % | 0.0 % | structure | [crop](photo-audit/x20_y-9.jpg) |
| 248 | x-3_y-17 | outer | 1.900 | 0.62 | 4,4 | 93.0 % | 22.0 % | 0.0 % | 9.3 % | 0.0 % | 0.32/0.65 | 86.1 % | 2.2 % | roads | [crop](photo-audit/x-3_y-17.jpg) |
| 249 | x26_y-8 | outer | 1.900 | 0.34 | 0,-4 | 86.4 % | 40.1 % | 0.4 % | 2.5 % | 0.0 % | - | 85.5 % | 0.0 % | - |  |
| 250 | x-27_y-14 | outer | 1.899 | 0.09 | 12,4 | 100.0 % | 43.2 % | 0.0 % | 0.8 % | 0.0 % | - | 100.0 % | 0.0 % | structure, orientation | [crop](photo-audit/x-27_y-14.jpg) |
| 251 | x-6_y-9 | outer | 1.899 | 0.23 | 4,4 | 96.4 % | 27.1 % | 0.0 % | 1.3 % | 0.0 % | - | 96.0 % | 1.2 % | structure, orientation | [crop](photo-audit/x-6_y-9.jpg) |
| 252 | x-12_y-10 | river-forest | 1.898 | 0.38 | 0,-4 | 89.9 % | 31.1 % | 0.0 % | 7.3 % | 0.0 % | - | 88.6 % | 0.1 % | - |  |
| 253 | x-48_y-16 | outer | 1.897 | 0.77 | 4,4 | 99.9 % | 9.8 % | 0.0 % | 3.7 % | 0.0 % | 0.06/0.90 | 99.9 % | 0.0 % | classes, roads | [crop](photo-audit/x-48_y-16.jpg) |
| 254 | x-36_y-12 | outer | 1.896 | 0.28 | 12,0 | 93.8 % | 31.4 % | 0.0 % | 3.3 % | 0.0 % | - | 93.0 % | 0.0 % | - |  |
| 255 | x-8_y-6 | inner-ring | 1.893 | 0.68 | 8,8 | 83.6 % | 34.1 % | 0.0 % | 0.8 % | 0.0 % | 0.58/0.69 | 65.8 % | 1.0 % | - |  |
| 256 | x37_y-5 | outer | 1.893 | 0.87 | 4,4 | 95.0 % | 17.6 % | 0.0 % | 0.9 % | 0.0 % | 0.20/0.91 | 89.7 % | 1.4 % | classes, roads | [crop](photo-audit/x37_y-5.jpg) |
| 257 | x30_y-8 | outer | 1.892 | 0.27 | 0,-4 | 93.3 % | 37.9 % | 0.1 % | 4.9 % | 0.0 % | - | 93.3 % | 0.0 % | - |  |
| 258 | x-17_y1 | inner-ring | 1.891 | 0.59 | 8,8 | 82.1 % | 29.6 % | 0.0 % | 10.2 % | 0.0 % | 0.64/0.93 | 89.4 % | 25.2 % | - |  |
| 259 | x-27_y-13 | outer | 1.890 | 0.11 | 4,-4 | 100.0 % | 39.0 % | 0.0 % | 0.4 % | 0.0 % | - | 100.0 % | 0.0 % | structure, orientation | [crop](photo-audit/x-27_y-13.jpg) |
| 260 | x25_y-12 | outer | 1.888 | 0.77 | 4,4 | 77.8 % | 27.1 % | 0.0 % | 0.3 % | 0.0 % | - | 79.0 % | 0.1 % | - |  |
| 261 | x-1_y-3 | inner-ring | 1.887 | 0.20 | 0,-32 | 99.9 % | 20.9 % | 0.0 % | 0.0 % | 0.0 % | - | 99.8 % | 0.0 % | structure, orientation, shift | [crop](photo-audit/x-1_y-3.jpg) |
| 262 | x-4_y-17 | outer | 1.886 | 0.52 | 4,4 | 90.1 % | 23.5 % | 0.0 % | 6.1 % | 0.0 % | 0.57/0.82 | 79.5 % | 6.1 % | - |  |
| 263 | x-61_y-2 | south-strip | 1.884 | 0.79 | 4,4 | 97.9 % | 11.0 % | 0.0 % | 2.3 % | 0.0 % | 0.10/0.85 | 97.1 % | 0.2 % | classes, roads | [crop](photo-audit/x-61_y-2.jpg) |
| 264 | x-40_y-17 | outer | 1.882 | 0.60 | 0,0 | 84.2 % | 17.7 % | 0.0 % | 2.4 % | 0.0 % | - | 80.5 % | 0.0 % | classes | [crop](photo-audit/x-40_y-17.jpg) |
| 265 | x-54_y-11 | outer | 1.880 | 0.43 | 4,0 | 99.2 % | 11.5 % | 0.0 % | 16.8 % | 0.0 % | - | 99.0 % | 0.0 % | classes, missing | [crop](photo-audit/x-54_y-11.jpg) |
| 266 | x-20_y-12 | outer | 1.879 | 0.20 | 0,4 | 99.7 % | 23.6 % | 0.0 % | 0.4 % | 0.0 % | - | 99.8 % | 0.1 % | structure, orientation | [crop](photo-audit/x-20_y-12.jpg) |
| 267 | x-64_y-8 | outer | 1.879 | 0.86 | 4,4 | 99.1 % | 9.3 % | 0.0 % | 0.8 % | 0.0 % | 0.00/0.86 | 99.1 % | 0.3 % | classes, roads | [crop](photo-audit/x-64_y-8.jpg) |
| 268 | x-53_y-4 | river-forest | 1.872 | 0.73 | 4,4 | 89.6 % | 26.1 % | 0.0 % | 1.5 % | 0.0 % | 0.15/0.67 | 86.2 % | 1.1 % | roads | [crop](photo-audit/x-53_y-4.jpg) |
| 269 | x17_y-9 | outer | 1.871 | 0.24 | 8,4 | 97.9 % | 31.7 % | 0.0 % | 0.0 % | 0.0 % | 0.10/0.29 | 97.2 % | 0.0 % | structure | [crop](photo-audit/x17_y-9.jpg) |
| 270 | x-58_y-9 | outer | 1.871 | 0.79 | 4,4 | 97.2 % | 13.2 % | 0.0 % | 1.1 % | 0.0 % | 0.17/0.93 | 94.4 % | 2.2 % | classes, roads | [crop](photo-audit/x-58_y-9.jpg) |
| 271 | x-56_y-7 | outer | 1.870 | 0.71 | 4,4 | 96.0 % | 16.5 % | 0.1 % | 5.9 % | 0.0 % | 0.25/0.80 | 93.0 % | 2.4 % | classes, roads | [crop](photo-audit/x-56_y-7.jpg) |
| 272 | x-28_y-2 | inner-ring | 1.869 | 0.61 | 0,4 | 87.1 % | 23.8 % | 0.0 % | 1.4 % | 0.0 % | 0.48/0.77 | 79.9 % | 5.5 % | - |  |
| 273 | x24_y-12 | outer | 1.867 | 0.67 | 4,4 | 78.9 % | 27.2 % | 0.0 % | 1.0 % | 0.0 % | - | 80.0 % | 0.6 % | - |  |
| 274 | x15_y-9 | outer | 1.867 | 0.18 | 20,8 | 98.2 % | 33.5 % | 0.0 % | 0.0 % | 0.0 % | - | 97.8 % | 0.1 % | structure, orientation | [crop](photo-audit/x15_y-9.jpg) |
| 275 | x-57_y-8 | outer | 1.866 | 0.66 | 4,4 | 99.4 % | 11.6 % | 0.0 % | 4.3 % | 0.0 % | 0.07/0.83 | 99.4 % | 0.4 % | classes, roads | [crop](photo-audit/x-57_y-8.jpg) |
| 276 | x-23_y-10 | outer | 1.866 | 0.15 | 8,4 | 98.2 % | 40.3 % | 0.0 % | 0.4 % | 0.0 % | - | 97.8 % | 0.1 % | structure, orientation | [crop](photo-audit/x-23_y-10.jpg) |
| 277 | x2_y-13 | river-forest | 1.866 | 0.63 | 0,0 | 82.7 % | 25.6 % | 0.0 % | 0.6 % | 0.0 % | - | 73.5 % | 0.4 % | - |  |
| 278 | x33_y-14 | outer | 1.863 | 0.23 | 0,-4 | 98.8 % | 25.6 % | 0.0 % | 2.2 % | 0.0 % | - | 98.6 % | 0.0 % | structure | [crop](photo-audit/x33_y-14.jpg) |
| 279 | x-51_y-9 | outer | 1.863 | 0.34 | 0,0 | 97.2 % | 14.3 % | 0.0 % | 5.1 % | 0.0 % | - | 97.0 % | 0.0 % | classes | [crop](photo-audit/x-51_y-9.jpg) |
| 280 | x-64_y-9 | outer | 1.862 | 0.44 | 0,0 | 97.2 % | 12.0 % | 0.0 % | 2.3 % | 0.0 % | 0.32/0.78 | 96.8 % | 0.0 % | classes, roads | [crop](photo-audit/x-64_y-9.jpg) |
| 281 | x-39_y-13 | outer | 1.860 | 0.18 | 0,-4 | 99.3 % | 33.1 % | 0.1 % | 0.6 % | 0.0 % | - | 98.9 % | 0.0 % | structure, orientation | [crop](photo-audit/x-39_y-13.jpg) |
| 282 | x30_y-17 | outer | 1.860 | 0.24 | 0,-8 | 99.9 % | 25.7 % | 0.0 % | 4.3 % | 0.0 % | - | 100.0 % | 0.0 % | structure | [crop](photo-audit/x30_y-17.jpg) |
| 283 | x19_y-12 | outer | 1.859 | 0.66 | 4,4 | 96.1 % | 19.2 % | 0.1 % | 4.9 % | 0.0 % | 0.18/0.72 | 87.6 % | 3.9 % | classes, roads | [crop](photo-audit/x19_y-12.jpg) |
| 284 | x-23_y-9 | outer | 1.856 | 0.14 | 8,4 | 98.7 % | 41.2 % | 0.0 % | 0.3 % | 0.0 % | - | 98.7 % | 0.0 % | structure, orientation | [crop](photo-audit/x-23_y-9.jpg) |
| 285 | x-56_y-10 | outer | 1.854 | 0.35 | 0,-4 | 95.4 % | 11.4 % | 0.0 % | 0.8 % | 0.0 % | 0.42/0.70 | 94.5 % | 0.0 % | classes | [crop](photo-audit/x-56_y-10.jpg) |
| 286 | x41_y-7 | outer | 1.854 | 0.74 | 4,4 | 94.2 % | 15.5 % | 0.0 % | 1.4 % | 0.0 % | 0.30/0.80 | 88.1 % | 0.0 % | classes, roads | [crop](photo-audit/x41_y-7.jpg) |
| 287 | x-61_y-5 | outer | 1.853 | 0.60 | 4,4 | 97.5 % | 13.7 % | 0.0 % | 2.0 % | 0.0 % | 0.14/0.88 | 96.6 % | 0.4 % | classes, roads | [crop](photo-audit/x-61_y-5.jpg) |
| 288 | x-29_y-3 | inner-ring | 1.851 | 0.74 | 0,4 | 82.0 % | 31.8 % | 0.0 % | 2.5 % | 0.0 % | 0.75/0.78 | 73.0 % | 7.1 % | - |  |
| 289 | x-56_y-16 | outer | 1.851 | 0.32 | 4,0 | 99.3 % | 16.6 % | 0.0 % | 6.8 % | 0.0 % | - | 99.2 % | 0.0 % | classes | [crop](photo-audit/x-56_y-16.jpg) |
| 290 | x-59_y-6 | outer | 1.850 | 0.55 | 8,8 | 99.2 % | 12.9 % | 0.0 % | 5.1 % | 0.0 % | 0.11/0.84 | 99.5 % | 1.8 % | classes, roads | [crop](photo-audit/x-59_y-6.jpg) |
| 291 | x0_y-5 | river-forest | 1.848 | 0.45 | 8,0 | 86.8 % | 21.9 % | 0.0 % | 0.8 % | 0.0 % | 0.79/0.83 | 82.5 % | 0.5 % | - |  |
| 292 | x-40_y-12 | outer | 1.848 | 0.15 | 8,4 | 99.5 % | 37.1 % | 0.0 % | 0.5 % | 0.0 % | - | 99.5 % | 0.0 % | structure, orientation | [crop](photo-audit/x-40_y-12.jpg) |
| 293 | x-63_y-7 | outer | 1.847 | 0.48 | 4,8 | 99.9 % | 14.6 % | 0.0 % | 4.6 % | 0.0 % | 0.14/0.85 | 99.9 % | 0.1 % | classes, roads | [crop](photo-audit/x-63_y-7.jpg) |
| 294 | x-26_y-14 | outer | 1.844 | 0.19 | 4,0 | 95.6 % | 41.8 % | 0.0 % | 0.1 % | 0.0 % | - | 95.1 % | 0.0 % | structure, orientation | [crop](photo-audit/x-26_y-14.jpg) |
| 295 | x27_y-8 | outer | 1.842 | 0.26 | 0,-8 | 94.3 % | 40.0 % | 0.9 % | 2.8 % | 0.0 % | - | 94.0 % | 0.0 % | - |  |
| 296 | x38_y-11 | outer | 1.842 | 0.42 | 8,8 | 98.2 % | 19.0 % | 0.0 % | 5.7 % | 0.0 % | 0.53/0.90 | 96.8 % | 0.2 % | classes | [crop](photo-audit/x38_y-11.jpg) |
| 297 | x30_y-7 | outer | 1.842 | 0.25 | 12,24 | 90.6 % | 47.1 % | 0.4 % | 0.8 % | 0.0 % | - | 89.8 % | 0.0 % | orientation | [crop](photo-audit/x30_y-7.jpg) |
| 298 | x-61_y-15 | outer | 1.841 | 0.56 | 4,8 | 98.2 % | 17.6 % | 0.0 % | 3.7 % | 0.0 % | 0.10/0.90 | 96.1 % | 5.6 % | classes, roads | [crop](photo-audit/x-61_y-15.jpg) |
| 299 | x31_y-4 | outer | 1.840 | 0.62 | 8,4 | 81.7 % | 35.7 % | 0.0 % | 0.1 % | 0.0 % | 0.35/0.49 | 74.0 % | 0.1 % | - |  |
| 300 | x-62_y-1 | south-strip | 1.840 | 0.76 | 4,4 | 96.9 % | 15.8 % | 0.0 % | 1.8 % | 0.0 % | 0.17/0.88 | 95.0 % | 1.0 % | classes, roads | [crop](photo-audit/x-62_y-1.jpg) |
| 301 | x18_y-10 | outer | 1.839 | 0.23 | 0,-4 | 94.3 % | 38.3 % | 0.1 % | 0.0 % | 0.0 % | - | 93.5 % | 0.0 % | structure, orientation | [crop](photo-audit/x18_y-10.jpg) |
| 302 | x1_y-12 | river-forest | 1.839 | 0.74 | 0,0 | 85.1 % | 22.7 % | 0.0 % | 0.0 % | 0.0 % | - | 73.2 % | 0.0 % | - |  |
| 303 | x-15_y-10 | river-forest | 1.838 | 0.61 | 8,4 | 83.4 % | 35.9 % | 0.0 % | 0.6 % | 0.0 % | 0.43/0.53 | 67.3 % | 5.1 % | - |  |
| 304 | x22_y-14 | outer | 1.838 | 0.41 | 8,0 | 89.2 % | 28.2 % | 0.0 % | 3.4 % | 0.0 % | - | 84.6 % | 0.1 % | - |  |
| 305 | x27_y-3 | river-forest | 1.838 | 0.69 | 4,8 | 86.0 % | 38.9 % | 0.0 % | 0.3 % | 0.0 % | 0.39/0.73 | 72.9 % | 0.4 % | - |  |
| 306 | x16_y-11 | outer | 1.837 | 0.62 | 4,4 | 91.1 % | 18.6 % | 0.0 % | 0.5 % | 0.0 % | 0.22/0.58 | 84.1 % | 1.1 % | classes, roads | [crop](photo-audit/x16_y-11.jpg) |
| 307 | x5_y-10 | outer | 1.837 | 0.29 | 4,4 | 99.0 % | 23.2 % | 0.0 % | 4.2 % | 0.0 % | 0.56/0.81 | 97.8 % | 21.8 % | - |  |
| 308 | x7_y-11 | outer | 1.837 | 0.63 | 0,0 | 83.6 % | 24.4 % | 0.0 % | 4.2 % | 0.0 % | - | 83.0 % | 0.3 % | - |  |
| 309 | x17_y-12 | outer | 1.836 | 0.75 | 0,-4 | 98.9 % | 6.1 % | 0.0 % | 17.5 % | 0.0 % | - | 97.4 % | 0.1 % | classes, missing | [crop](photo-audit/x17_y-12.jpg) |
| 310 | x-62_y3 | south-strip | 1.836 | 0.78 | 0,-4 | 96.1 % | 12.6 % | 0.0 % | 1.7 % | 0.0 % | 0.11/0.71 | 94.7 % | 0.7 % | classes, roads | [crop](photo-audit/x-62_y3.jpg) |
| 311 | x-60_y1 | south-strip | 1.834 | 0.70 | 4,4 | 93.4 % | 18.3 % | 0.0 % | 1.9 % | 0.0 % | 0.33/0.88 | 90.6 % | 4.5 % | classes, roads | [crop](photo-audit/x-60_y1.jpg) |
| 312 | x-26_y-15 | outer | 1.833 | 0.12 | 0,0 | 99.3 % | 45.2 % | 0.0 % | 0.0 % | 0.0 % | - | 99.3 % | 0.0 % | structure, orientation | [crop](photo-audit/x-26_y-15.jpg) |
| 313 | x-63_y-1 | south-strip | 1.833 | 0.75 | 4,4 | 98.3 % | 12.7 % | 0.0 % | 1.8 % | 0.0 % | 0.20/0.91 | 95.9 % | 0.6 % | classes, roads | [crop](photo-audit/x-63_y-1.jpg) |
| 314 | x32_y-11 | outer | 1.832 | 0.81 | 4,4 | 90.8 % | 23.4 % | 0.0 % | 0.3 % | 0.0 % | 0.17/0.66 | 86.8 % | 0.1 % | roads | [crop](photo-audit/x32_y-11.jpg) |
| 315 | x-1_y-17 | outer | 1.831 | 0.63 | 4,4 | 85.5 % | 31.8 % | 0.0 % | 0.3 % | 0.0 % | 0.29/0.47 | 73.6 % | 0.2 % | - |  |
| 316 | x-64_y-11 | outer | 1.830 | 0.73 | 4,4 | 99.6 % | 13.2 % | 0.0 % | 2.8 % | 0.0 % | 0.13/0.92 | 99.5 % | 0.4 % | classes, roads | [crop](photo-audit/x-64_y-11.jpg) |
| 317 | x30_y-4 | outer | 1.830 | 0.60 | 0,-4 | 86.0 % | 31.3 % | 0.0 % | 0.1 % | 0.0 % | 0.39/0.71 | 79.9 % | 0.5 % | - |  |
| 318 | x20_y-4 | river-forest | 1.827 | 0.78 | 0,4 | 84.3 % | 36.9 % | 0.0 % | 0.1 % | 0.0 % | 0.55/0.79 | 74.3 % | 0.2 % | - |  |
| 319 | x39_y-14 | outer | 1.827 | 0.36 | 4,8 | 96.4 % | 16.8 % | 0.0 % | 2.3 % | 0.0 % | - | 89.5 % | 0.1 % | orientation, classes | [crop](photo-audit/x39_y-14.jpg) |
| 320 | x-57_y-9 | outer | 1.824 | 0.67 | 4,4 | 99.6 % | 12.1 % | 0.0 % | 2.5 % | 0.0 % | 0.14/0.90 | 99.7 % | 0.2 % | classes, roads | [crop](photo-audit/x-57_y-9.jpg) |
| 321 | x-35_y-8 | outer | 1.824 | 0.26 | 0,-4 | 94.7 % | 32.0 % | 0.0 % | 0.1 % | 0.0 % | - | 94.9 % | 0.0 % | - |  |
| 322 | x-63_y-11 | outer | 1.823 | 0.52 | 4,4 | 99.5 % | 15.2 % | 0.0 % | 6.6 % | 0.0 % | 0.23/0.89 | 98.8 % | 1.9 % | classes, roads | [crop](photo-audit/x-63_y-11.jpg) |
| 323 | x-63_y-3 | south-strip | 1.822 | 0.68 | 4,0 | 96.2 % | 12.3 % | 0.0 % | 2.9 % | 0.0 % | 0.36/0.89 | 95.4 % | 0.1 % | classes | [crop](photo-audit/x-63_y-3.jpg) |
| 324 | x40_y-14 | outer | 1.821 | 0.41 | 8,4 | 95.3 % | 16.2 % | 0.0 % | 5.1 % | 0.0 % | - | 89.3 % | 1.9 % | classes | [crop](photo-audit/x40_y-14.jpg) |
| 325 | x-22_y-10 | outer | 1.821 | 0.28 | 4,4 | 93.5 % | 32.5 % | 0.0 % | 1.9 % | 0.0 % | - | 92.2 % | 7.2 % | orientation | [crop](photo-audit/x-22_y-10.jpg) |
| 326 | x9_y1 | inner-ring | 1.821 | 0.69 | 4,8 | 84.2 % | 38.9 % | 0.0 % | 13.0 % | 0.0 % | 0.83/0.92 | 87.5 % | 7.6 % | - |  |
| 327 | x-48_y-5 | river-forest | 1.820 | 0.44 | 0,0 | 91.1 % | 31.8 % | 0.0 % | 0.6 % | 0.0 % | 0.34/0.78 | 90.0 % | 0.0 % | roads | [crop](photo-audit/x-48_y-5.jpg) |
| 328 | x-63_y-5 | outer | 1.819 | 0.77 | 4,4 | 98.3 % | 14.6 % | 0.0 % | 2.9 % | 0.0 % | 0.17/0.88 | 97.5 % | 0.6 % | classes, roads | [crop](photo-audit/x-63_y-5.jpg) |
| 329 | x9_y-11 | outer | 1.819 | 0.61 | 0,-4 | 83.1 % | 26.7 % | 0.0 % | 2.3 % | 0.0 % | - | 79.8 % | 0.0 % | - |  |
| 330 | x-62_y-5 | outer | 1.819 | 0.74 | 4,4 | 99.0 % | 10.2 % | 0.0 % | 1.5 % | 0.0 % | 0.18/0.90 | 98.3 % | 0.5 % | classes, roads | [crop](photo-audit/x-62_y-5.jpg) |
| 331 | x-29_y-4 | inner-ring | 1.817 | 0.54 | 0,-4 | 87.1 % | 31.7 % | 0.0 % | 2.2 % | 0.0 % | 0.42/0.84 | 84.1 % | 7.1 % | - |  |
| 332 | x-63_y-4 | river-forest | 1.817 | 0.61 | 0,4 | 95.9 % | 14.5 % | 0.0 % | 3.8 % | 0.0 % | 0.32/0.85 | 95.8 % | 1.3 % | classes, roads | [crop](photo-audit/x-63_y-4.jpg) |
| 333 | x6_y-7 | river-forest | 1.816 | 0.35 | 0,4 | 96.9 % | 25.5 % | 0.4 % | 4.5 % | 0.0 % | 0.69/0.78 | 93.1 % | 1.8 % | - |  |
| 334 | x-59_y-15 | outer | 1.813 | 0.52 | 4,4 | 95.9 % | 13.5 % | 0.0 % | 6.0 % | 0.0 % | 0.41/0.79 | 94.6 % | 0.0 % | classes | [crop](photo-audit/x-59_y-15.jpg) |
| 335 | x-59_y-9 | outer | 1.813 | 0.86 | 4,4 | 98.2 % | 14.5 % | 0.0 % | 1.9 % | 0.0 % | 0.11/0.86 | 97.7 % | 3.0 % | classes, roads | [crop](photo-audit/x-59_y-9.jpg) |
| 336 | x-63_y3 | south-strip | 1.812 | 0.66 | 0,-4 | 95.8 % | 15.8 % | 0.0 % | 3.6 % | 0.0 % | 0.15/0.69 | 95.1 % | 0.9 % | classes, roads | [crop](photo-audit/x-63_y3.jpg) |
| 337 | x-62_y-3 | south-strip | 1.812 | 0.68 | 4,4 | 94.4 % | 17.8 % | 0.0 % | 1.7 % | 0.0 % | 0.34/0.86 | 90.1 % | 2.9 % | classes, roads | [crop](photo-audit/x-62_y-3.jpg) |
| 338 | x20_y-6 | outer | 1.812 | 0.54 | 8,8 | 88.3 % | 27.6 % | 0.0 % | 1.0 % | 0.0 % | 0.50/0.83 | 82.7 % | 0.3 % | - |  |
| 339 | x-29_y-13 | outer | 1.810 | 0.12 | 8,0 | 99.2 % | 47.2 % | 0.0 % | 0.1 % | 0.0 % | - | 99.3 % | 0.0 % | structure, orientation | [crop](photo-audit/x-29_y-13.jpg) |
| 340 | x12_y-14 | outer | 1.808 | 0.82 | 4,4 | 94.1 % | 25.6 % | 0.0 % | 2.9 % | 0.0 % | 0.13/0.78 | 86.6 % | 14.6 % | roads | [crop](photo-audit/x12_y-14.jpg) |
| 341 | x-41_y-16 | outer | 1.808 | 0.78 | 4,0 | 85.2 % | 16.3 % | 0.0 % | 1.1 % | 0.0 % | - | 84.8 % | 0.0 % | classes | [crop](photo-audit/x-41_y-16.jpg) |
| 342 | x-58_y-10 | outer | 1.807 | 0.64 | 4,4 | 97.1 % | 15.1 % | 0.0 % | 2.9 % | 0.0 % | 0.21/0.85 | 94.7 % | 7.1 % | classes, roads | [crop](photo-audit/x-58_y-10.jpg) |
| 343 | x-60_y-15 | outer | 1.806 | 0.77 | 4,4 | 99.6 % | 14.4 % | 0.0 % | 2.3 % | 0.0 % | 0.14/0.93 | 99.5 % | 0.1 % | classes, roads | [crop](photo-audit/x-60_y-15.jpg) |
| 344 | x-48_y-17 | outer | 1.805 | 0.67 | 8,4 | 98.5 % | 15.1 % | 0.0 % | 2.4 % | 0.0 % | 0.12/0.86 | 98.9 % | 0.4 % | classes, roads | [crop](photo-audit/x-48_y-17.jpg) |
| 345 | x-61_y3 | south-strip | 1.804 | 0.75 | 4,8 | 91.9 % | 21.0 % | 0.0 % | 1.1 % | 0.0 % | 0.28/0.70 | 85.2 % | 5.8 % | roads | [crop](photo-audit/x-61_y3.jpg) |
| 346 | x-40_y-10 | outer | 1.801 | 0.17 | 8,-8 | 99.1 % | 38.8 % | 0.0 % | 0.0 % | 0.0 % | - | 99.1 % | 0.0 % | structure, orientation | [crop](photo-audit/x-40_y-10.jpg) |
| 347 | x-60_y-13 | outer | 1.801 | 0.63 | 4,8 | 98.8 % | 16.5 % | 0.0 % | 5.0 % | 0.0 % | 0.18/0.82 | 96.9 % | 1.3 % | classes, roads | [crop](photo-audit/x-60_y-13.jpg) |
| 348 | x-60_y-6 | outer | 1.797 | 0.79 | 4,4 | 99.6 % | 15.3 % | 0.0 % | 4.3 % | 0.0 % | 0.09/0.80 | 98.9 % | 1.8 % | classes, roads | [crop](photo-audit/x-60_y-6.jpg) |
| 349 | x31_y-5 | outer | 1.796 | 0.64 | 4,4 | 80.0 % | 32.6 % | 0.0 % | 0.0 % | 0.0 % | - | 77.8 % | 0.0 % | - |  |
| 350 | x0_y-15 | river-forest | 1.796 | 0.73 | 0,-4 | 92.1 % | 25.9 % | 0.0 % | 0.5 % | 0.0 % | 0.14/0.61 | 85.0 % | 0.2 % | roads | [crop](photo-audit/x0_y-15.jpg) |
| 351 | x27_y-12 | outer | 1.796 | 0.79 | 4,4 | 81.5 % | 25.7 % | 0.0 % | 0.1 % | 0.0 % | - | 82.0 % | 0.0 % | - |  |
| 352 | x-55_y-8 | outer | 1.793 | 0.80 | 4,4 | 99.6 % | 12.7 % | 0.0 % | 2.4 % | 0.0 % | 0.18/0.91 | 99.7 % | 0.5 % | classes, roads | [crop](photo-audit/x-55_y-8.jpg) |
| 353 | x-64_y-7 | outer | 1.792 | 0.81 | 4,4 | 99.1 % | 11.9 % | 0.0 % | 2.0 % | 0.0 % | 0.20/0.89 | 99.0 % | 0.4 % | classes, roads | [crop](photo-audit/x-64_y-7.jpg) |
| 354 | x9_y-15 | outer | 1.791 | 0.37 | 0,-4 | 95.4 % | 19.6 % | 0.0 % | 4.6 % | 0.0 % | - | 94.7 % | 0.3 % | classes | [crop](photo-audit/x9_y-15.jpg) |
| 355 | x-20_y-2 | inner-ring | 1.791 | 0.62 | 4,4 | 85.9 % | 30.0 % | 0.0 % | 2.7 % | 0.0 % | 0.49/0.54 | 75.8 % | 2.0 % | - |  |
| 356 | x-35_y-15 | outer | 1.791 | 0.35 | 4,4 | 97.0 % | 31.3 % | 0.0 % | 3.8 % | 0.0 % | 0.41/0.67 | 95.7 % | 2.0 % | - |  |
| 357 | x12_y-4 | river-forest | 1.789 | 0.85 | 4,4 | 84.3 % | 36.4 % | 0.0 % | 0.0 % | 0.0 % | 0.70/0.75 | 68.7 % | 0.3 % | - |  |
| 358 | x-55_y3 | south-strip | 1.788 | 0.81 | 0,4 | 88.5 % | 32.1 % | 0.0 % | 3.4 % | 0.0 % | 0.85/0.95 | 70.1 % | 7.7 % | - |  |
| 359 | x5_y-5 | inner-ring | 1.788 | 0.79 | 0,4 | 90.1 % | 30.1 % | 0.0 % | 0.5 % | 0.0 % | 0.64/0.90 | 71.9 % | 5.9 % | - |  |
| 360 | x-60_y-16 | outer | 1.784 | 0.72 | 4,4 | 99.6 % | 11.3 % | 0.0 % | 1.4 % | 0.0 % | 0.18/0.90 | 99.7 % | 0.2 % | classes, roads | [crop](photo-audit/x-60_y-16.jpg) |
| 361 | x14_y-8 | outer | 1.780 | 0.26 | 4,0 | 96.1 % | 33.0 % | 0.0 % | 0.0 % | 0.0 % | - | 94.6 % | 0.0 % | orientation | [crop](photo-audit/x14_y-8.jpg) |
| 362 | x-64_y-6 | outer | 1.779 | 0.54 | 4,4 | 98.1 % | 14.1 % | 0.0 % | 3.8 % | 0.0 % | 0.26/0.83 | 97.8 % | 0.4 % | classes, roads | [crop](photo-audit/x-64_y-6.jpg) |
| 363 | x32_y-6 | outer | 1.778 | 0.29 | 0,-4 | 92.6 % | 39.4 % | 0.1 % | 1.3 % | 0.0 % | - | 93.1 % | 0.0 % | - |  |
| 364 | x40_y-7 | outer | 1.777 | 0.72 | 4,4 | 94.8 % | 15.4 % | 0.0 % | 2.2 % | 0.0 % | 0.39/0.77 | 89.3 % | 2.7 % | classes | [crop](photo-audit/x40_y-7.jpg) |
| 365 | x-61_y-16 | outer | 1.776 | 0.76 | 4,4 | 99.3 % | 13.8 % | 0.0 % | 1.5 % | 0.0 % | 0.12/0.86 | 99.4 % | 1.7 % | classes, roads | [crop](photo-audit/x-61_y-16.jpg) |
| 366 | x41_y-16 | outer | 1.776 | 0.63 | 8,4 | 88.6 % | 23.5 % | 0.0 % | 3.7 % | 0.0 % | - | 78.2 % | 1.9 % | roofs_no_road | [crop](photo-audit/x41_y-16.jpg) |
| 367 | x-7_y-8 | outer | 1.775 | 0.39 | 8,8 | 90.1 % | 28.1 % | 0.0 % | 0.0 % | 0.0 % | - | 87.2 % | 0.0 % | - |  |
| 368 | x-46_y-15 | outer | 1.774 | 0.82 | 4,4 | 98.8 % | 16.7 % | 0.0 % | 1.8 % | 0.0 % | 0.02/0.77 | 99.0 % | 0.5 % | classes, roads | [crop](photo-audit/x-46_y-15.jpg) |
| 369 | x-47_y-15 | outer | 1.774 | 0.66 | 4,4 | 99.7 % | 15.8 % | 0.0 % | 1.1 % | 0.0 % | 0.05/0.85 | 99.8 % | 0.2 % | classes, roads | [crop](photo-audit/x-47_y-15.jpg) |
| 370 | x2_y-4 | inner-ring | 1.774 | 0.63 | 0,0 | 91.0 % | 15.7 % | 0.1 % | 0.0 % | 0.0 % | 0.48/0.73 | 87.5 % | 0.7 % | classes | [crop](photo-audit/x2_y-4.jpg) |
| 371 | x-61_y-4 | river-forest | 1.773 | 0.71 | 4,4 | 97.3 % | 18.5 % | 0.0 % | 1.7 % | 0.0 % | 0.18/0.88 | 96.2 % | 3.5 % | classes, roads | [crop](photo-audit/x-61_y-4.jpg) |
| 372 | x13_y-14 | outer | 1.771 | 0.43 | 4,4 | 99.4 % | 27.0 % | 0.0 % | 10.5 % | 0.0 % | 0.26/0.79 | 99.0 % | 18.7 % | roads | [crop](photo-audit/x13_y-14.jpg) |
| 373 | x-63_y-9 | outer | 1.766 | 0.76 | 4,4 | 98.7 % | 12.3 % | 0.0 % | 2.0 % | 0.0 % | 0.14/0.76 | 98.7 % | 0.2 % | classes, roads | [crop](photo-audit/x-63_y-9.jpg) |
| 374 | x-59_y3 | south-strip | 1.765 | 0.44 | 8,12 | 92.7 % | 15.6 % | 0.1 % | 5.6 % | 0.0 % | 0.27/0.77 | 94.4 % | 2.8 % | classes | [crop](photo-audit/x-59_y3.jpg) |
| 375 | x-9_y-7 | river-forest | 1.765 | 0.69 | 4,4 | 85.9 % | 42.8 % | 0.0 % | 0.9 % | 0.0 % | 0.69/0.83 | 65.7 % | 3.7 % | - |  |
| 376 | x-31_y-15 | outer | 1.763 | 0.24 | 4,8 | 98.6 % | 37.8 % | 0.0 % | 0.4 % | 0.0 % | 0.43/0.56 | 98.1 % | 0.3 % | structure | [crop](photo-audit/x-31_y-15.jpg) |
| 377 | x-62_y-11 | outer | 1.762 | 0.65 | 8,4 | 99.6 % | 15.6 % | 0.0 % | 1.7 % | 0.0 % | 0.12/0.87 | 99.2 % | 0.9 % | classes, roads | [crop](photo-audit/x-62_y-11.jpg) |
| 378 | x-45_y-9 | outer | 1.762 | 0.23 | 4,0 | 98.3 % | 33.9 % | 0.0 % | 0.4 % | 0.0 % | - | 98.5 % | 0.0 % | structure | [crop](photo-audit/x-45_y-9.jpg) |
| 379 | x-60_y-14 | outer | 1.758 | 0.77 | 4,4 | 99.9 % | 12.7 % | 0.0 % | 2.5 % | 0.0 % | 0.22/0.89 | 99.8 % | 1.0 % | classes, roads | [crop](photo-audit/x-60_y-14.jpg) |
| 380 | x-28_y-7 | outer | 1.758 | 0.14 | 8,4 | 99.9 % | 46.2 % | 0.0 % | 0.0 % | 0.0 % | - | 99.8 % | 0.0 % | structure, orientation | [crop](photo-audit/x-28_y-7.jpg) |
| 381 | x16_y-16 | outer | 1.758 | 0.45 | 8,8 | 98.9 % | 18.1 % | 0.0 % | 7.6 % | 0.0 % | 0.47/0.88 | 98.8 % | 12.0 % | classes | [crop](photo-audit/x16_y-16.jpg) |
| 382 | x38_y-8 | outer | 1.757 | 0.46 | 0,4 | 93.4 % | 13.3 % | 0.0 % | 5.2 % | 0.0 % | 0.84/0.95 | 92.0 % | 0.2 % | classes | [crop](photo-audit/x38_y-8.jpg) |
| 383 | x-64_y2 | south-strip | 1.756 | 0.79 | 4,4 | 95.2 % | 17.8 % | 0.0 % | 3.1 % | 0.0 % | 0.44/0.89 | 93.6 % | 2.0 % | classes | [crop](photo-audit/x-64_y2.jpg) |
| 384 | x-21_y-2 | inner-ring | 1.755 | 0.68 | 4,4 | 89.1 % | 33.0 % | 0.0 % | 1.0 % | 0.0 % | 0.63/0.83 | 72.7 % | 5.4 % | - |  |
| 385 | x-37_y-17 | outer | 1.753 | 0.31 | 8,8 | 98.2 % | 33.9 % | 0.0 % | 1.0 % | 0.0 % | 0.26/0.53 | 98.3 % | 0.7 % | roads | [crop](photo-audit/x-37_y-17.jpg) |
| 386 | x-28_y-11 | outer | 1.753 | 0.20 | 8,4 | 97.8 % | 41.7 % | 0.0 % | 0.1 % | 0.0 % | - | 97.7 % | 0.0 % | structure, orientation | [crop](photo-audit/x-28_y-11.jpg) |
| 387 | x16_y-7 | outer | 1.751 | 0.31 | 0,-4 | 93.5 % | 36.4 % | 0.0 % | 0.4 % | 0.0 % | - | 90.5 % | 0.0 % | - |  |
| 388 | x-62_y-4 | river-forest | 1.748 | 0.65 | 4,4 | 98.0 % | 16.4 % | 0.0 % | 1.3 % | 0.0 % | 0.21/0.87 | 97.2 % | 2.9 % | classes, roads | [crop](photo-audit/x-62_y-4.jpg) |
| 389 | x-42_y-14 | outer | 1.748 | 0.23 | 0,0 | 98.7 % | 35.8 % | 0.0 % | 1.8 % | 0.0 % | - | 98.6 % | 0.0 % | structure | [crop](photo-audit/x-42_y-14.jpg) |
| 390 | x25_y-17 | outer | 1.747 | 0.79 | 4,4 | 96.7 % | 15.1 % | 0.0 % | 1.1 % | 0.0 % | 0.17/0.62 | 89.4 % | 4.1 % | classes, roads | [crop](photo-audit/x25_y-17.jpg) |
| 391 | x-62_y-9 | outer | 1.746 | 0.60 | 8,8 | 99.4 % | 17.0 % | 0.0 % | 3.6 % | 0.0 % | 0.20/0.86 | 99.2 % | 1.0 % | classes, roads | [crop](photo-audit/x-62_y-9.jpg) |
| 392 | x-58_y-8 | outer | 1.746 | 0.87 | 4,4 | 98.0 % | 15.6 % | 0.0 % | 1.4 % | 0.0 % | 0.10/0.75 | 97.6 % | 3.0 % | classes, roads | [crop](photo-audit/x-58_y-8.jpg) |
| 393 | x-9_y-17 | outer | 1.745 | 0.40 | 0,0 | 96.1 % | 31.5 % | 0.0 % | 4.0 % | 0.0 % | 0.22/0.51 | 93.7 % | 2.4 % | roads | [crop](photo-audit/x-9_y-17.jpg) |
| 394 | x-59_y-14 | outer | 1.743 | 0.84 | 4,4 | 99.1 % | 9.8 % | 0.0 % | 0.8 % | 0.0 % | 0.32/0.91 | 98.7 % | 0.1 % | classes, roads | [crop](photo-audit/x-59_y-14.jpg) |
| 395 | x-44_y-2 | south-strip | 1.742 | 0.68 | 4,8 | 92.9 % | 22.9 % | 0.0 % | 2.7 % | 0.0 % | 0.47/0.76 | 86.1 % | 2.5 % | - |  |
| 396 | x-48_y-1 | south-strip | 1.742 | 0.66 | 4,4 | 91.6 % | 25.1 % | 0.0 % | 2.7 % | 0.0 % | 0.36/0.75 | 91.1 % | 3.0 % | - |  |
| 397 | x1_y-6 | inner-ring | 1.742 | 0.35 | 4,8 | 96.1 % | 21.1 % | 0.0 % | 0.6 % | 0.0 % | - | 94.4 % | 0.0 % | - |  |
| 398 | x-4_y-6 | river-forest | 1.741 | 0.81 | 0,-4 | 86.0 % | 29.6 % | 0.0 % | 0.0 % | 0.0 % | - | 74.3 % | 0.0 % | - |  |
| 399 | x-7_y1 | sonhos-boca | 1.739 | 0.79 | 0,-4 | 83.7 % | 46.2 % | 0.0 % | 0.4 % | 0.0 % | 0.52/0.67 | 70.5 % | 0.5 % | - |  |
| 400 | x-49_y-5 | river-forest | 1.738 | 0.52 | 0,4 | 80.9 % | 34.6 % | 0.0 % | 1.0 % | 0.0 % | - | 81.8 % | 0.1 % | - |  |
| 401 | x-57_y-11 | outer | 1.734 | 0.79 | 0,-4 | 99.7 % | 9.5 % | 0.0 % | 1.1 % | 0.0 % | 0.16/0.76 | 99.7 % | 0.0 % | classes, roads | [crop](photo-audit/x-57_y-11.jpg) |
| 402 | x25_y-9 | outer | 1.732 | 0.26 | 0,-8 | 97.3 % | 37.7 % | 0.4 % | 1.4 % | 0.0 % | - | 97.0 % | 0.0 % | - |  |
| 403 | x-60_y-3 | south-strip | 1.732 | 0.74 | 4,4 | 98.2 % | 20.2 % | 0.0 % | 2.8 % | 0.0 % | 0.23/0.90 | 98.4 % | 2.1 % | roads | [crop](photo-audit/x-60_y-3.jpg) |
| 404 | x8_y1 | inner-ring | 1.730 | 0.74 | 4,8 | 86.4 % | 37.8 % | 0.0 % | 8.6 % | 0.0 % | 0.84/0.93 | 83.9 % | 8.4 % | - |  |
| 405 | x-30_y-17 | outer | 1.730 | 0.40 | 4,4 | 94.9 % | 32.6 % | 0.0 % | 2.0 % | 0.0 % | 0.52/0.82 | 93.5 % | 0.2 % | - |  |
| 406 | x-33_y-9 | outer | 1.728 | 0.23 | 0,0 | 98.8 % | 34.4 % | 0.0 % | 0.0 % | 0.0 % | - | 98.9 % | 0.1 % | structure | [crop](photo-audit/x-33_y-9.jpg) |
| 407 | x-58_y-6 | outer | 1.728 | 0.71 | 4,4 | 98.7 % | 11.1 % | 0.0 % | 1.1 % | 0.0 % | 0.38/0.94 | 98.4 % | 0.5 % | classes | [crop](photo-audit/x-58_y-6.jpg) |
| 408 | x7_y1 | inner-ring | 1.726 | 0.76 | 0,4 | 85.6 % | 38.1 % | 0.0 % | 7.9 % | 0.0 % | 0.75/0.91 | 85.7 % | 12.9 % | - |  |
| 409 | x36_y-12 | outer | 1.725 | 0.34 | 8,4 | 97.6 % | 24.4 % | 0.0 % | 3.1 % | 0.0 % | - | 96.8 % | 0.0 % | - |  |
| 410 | x23_y-8 | outer | 1.723 | 0.56 | 0,-8 | 80.1 % | 37.0 % | 0.0 % | 0.0 % | 0.0 % | 0.08/0.23 | 80.5 % | 0.0 % | - |  |
| 411 | x-54_y-8 | outer | 1.723 | 0.75 | 8,4 | 97.8 % | 19.2 % | 0.0 % | 1.0 % | 0.0 % | 0.25/0.90 | 96.9 % | 1.7 % | classes, roads | [crop](photo-audit/x-54_y-8.jpg) |
| 412 | x10_y1 | inner-ring | 1.722 | 0.65 | 4,8 | 84.6 % | 37.3 % | 0.0 % | 7.5 % | 0.0 % | 0.76/0.91 | 85.8 % | 16.0 % | - |  |
| 413 | x-34_y-2 | inner-ring | 1.720 | 0.62 | 4,4 | 90.0 % | 25.5 % | 0.0 % | 3.3 % | 0.0 % | 0.65/0.74 | 81.4 % | 3.9 % | - |  |
| 414 | x-10_y-10 | outer | 1.720 | 0.39 | 12,4 | 90.7 % | 31.8 % | 0.0 % | 1.5 % | 0.0 % | - | 89.9 % | 0.0 % | - |  |
| 415 | x-62_y-7 | outer | 1.719 | 0.91 | 4,4 | 99.7 % | 15.8 % | 0.0 % | 1.4 % | 0.0 % | 0.17/0.85 | 99.6 % | 1.2 % | classes, roads | [crop](photo-audit/x-62_y-7.jpg) |
| 416 | x-33_y-5 | river-forest | 1.717 | 0.26 | 12,4 | 98.0 % | 33.7 % | 0.0 % | 0.9 % | 0.0 % | 0.28/0.63 | 97.9 % | 0.5 % | - |  |
| 417 | x-30_y-12 | outer | 1.717 | 0.28 | 0,4 | 94.4 % | 40.9 % | 0.0 % | 0.3 % | 0.0 % | - | 93.4 % | 0.6 % | orientation | [crop](photo-audit/x-30_y-12.jpg) |
| 418 | x-52_y-4 | river-forest | 1.715 | 0.77 | 4,4 | 91.4 % | 28.5 % | 0.0 % | 0.6 % | 0.0 % | 0.46/0.80 | 84.8 % | 1.4 % | - |  |
| 419 | x8_y-14 | outer | 1.714 | 0.52 | 4,4 | 86.4 % | 29.7 % | 0.0 % | 2.3 % | 0.0 % | 0.00/0.28 | 80.6 % | 0.2 % | - |  |
| 420 | x-8_y0 | sonhos-boca | 1.713 | 0.73 | 4,4 | 88.5 % | 36.3 % | 0.0 % | 0.0 % | 0.0 % | 0.19/0.57 | 83.5 % | 2.3 % | roads | [crop](photo-audit/x-8_y0.jpg) |
| 421 | x25_y-14 | outer | 1.711 | 0.79 | 4,4 | 87.0 % | 24.4 % | 0.0 % | 1.0 % | 0.0 % | - | 82.5 % | 0.0 % | - |  |
| 422 | x31_y-7 | outer | 1.711 | 0.48 | 0,-4 | 79.2 % | 43.4 % | 0.0 % | 0.1 % | 0.0 % | - | 80.6 % | 0.0 % | - |  |
| 423 | x-6_y-7 | outer | 1.710 | 0.30 | 0,-4 | 97.2 % | 26.3 % | 0.0 % | 0.1 % | 0.0 % | - | 97.6 % | 0.0 % | - |  |
| 424 | x-35_y-14 | outer | 1.706 | 0.28 | 4,4 | 97.1 % | 32.5 % | 0.0 % | 0.3 % | 0.0 % | 0.63/0.46 | 96.0 % | 0.4 % | orientation | [crop](photo-audit/x-35_y-14.jpg) |
| 425 | x15_y-5 | river-forest | 1.706 | 0.81 | 4,4 | 87.6 % | 35.8 % | 0.0 % | 0.3 % | 0.0 % | 0.43/0.62 | 78.1 % | 0.1 % | - |  |
| 426 | x-8_y-17 | outer | 1.706 | 0.64 | 0,-4 | 92.8 % | 25.6 % | 0.0 % | 1.3 % | 0.0 % | 0.01/0.42 | 91.2 % | 0.2 % | roads | [crop](photo-audit/x-8_y-17.jpg) |
| 427 | x34_y-10 | outer | 1.703 | 0.59 | 4,8 | 97.4 % | 19.4 % | 0.0 % | 2.2 % | 0.0 % | 0.28/0.82 | 96.2 % | 0.4 % | classes, roads | [crop](photo-audit/x34_y-10.jpg) |
| 428 | x40_y-11 | outer | 1.703 | 0.50 | 0,4 | 95.3 % | 11.0 % | 0.0 % | 4.5 % | 0.0 % | - | 87.4 % | 0.0 % | classes | [crop](photo-audit/x40_y-11.jpg) |
| 429 | x-28_y-16 | outer | 1.702 | 0.37 | 8,4 | 95.4 % | 33.7 % | 0.1 % | 1.0 % | 0.0 % | 0.25/0.46 | 94.3 % | 0.3 % | roads | [crop](photo-audit/x-28_y-16.jpg) |
| 430 | x-59_y-4 | river-forest | 1.702 | 0.78 | 4,4 | 98.8 % | 20.5 % | 0.0 % | 2.0 % | 0.0 % | 0.21/0.87 | 97.7 % | 2.4 % | roads | [crop](photo-audit/x-59_y-4.jpg) |
| 431 | x40_y0 | inner-ring | 1.702 | 0.78 | 4,0 | 90.4 % | 33.7 % | 0.0 % | 1.3 % | 0.0 % | 0.59/0.80 | 76.1 % | 3.7 % | - |  |
| 432 | x-50_y-5 | river-forest | 1.700 | 0.62 | 4,4 | 88.6 % | 17.3 % | 0.0 % | 1.1 % | 0.0 % | - | 87.8 % | 0.0 % | classes | [crop](photo-audit/x-50_y-5.jpg) |
| 433 | x-64_y-12 | outer | 1.700 | 0.77 | 4,4 | 99.5 % | 13.4 % | 0.0 % | 2.2 % | 0.0 % | 0.32/0.87 | 99.2 % | 1.1 % | classes, roads | [crop](photo-audit/x-64_y-12.jpg) |
| 434 | x-59_y-13 | outer | 1.699 | 0.75 | 4,4 | 98.6 % | 17.7 % | 0.0 % | 3.4 % | 0.0 % | 0.29/0.81 | 96.1 % | 4.2 % | classes, roads | [crop](photo-audit/x-59_y-13.jpg) |
| 435 | x-31_y-16 | outer | 1.699 | 0.33 | 4,4 | 95.4 % | 38.2 % | 0.0 % | 3.7 % | 0.0 % | 0.67/0.73 | 94.7 % | 1.0 % | - |  |
| 436 | x-49_y2 | south-strip | 1.698 | 0.69 | 4,8 | 91.7 % | 28.6 % | 0.0 % | 4.2 % | 0.0 % | 0.67/0.93 | 86.5 % | 5.6 % | - |  |
| 437 | x-55_y-7 | outer | 1.697 | 0.81 | 4,4 | 97.4 % | 19.8 % | 0.0 % | 2.7 % | 0.0 % | 0.40/0.86 | 93.1 % | 2.5 % | classes | [crop](photo-audit/x-55_y-7.jpg) |
| 438 | x22_y-16 | outer | 1.697 | 0.72 | 4,0 | 99.7 % | 6.6 % | 0.0 % | 12.6 % | 0.0 % | - | 99.6 % | 0.0 % | classes | [crop](photo-audit/x22_y-16.jpg) |
| 439 | x35_y-11 | outer | 1.696 | 0.36 | 0,-4 | 99.0 % | 20.5 % | 0.0 % | 3.6 % | 0.0 % | - | 97.6 % | 0.0 % | - |  |
| 440 | x40_y-17 | outer | 1.696 | 0.76 | 4,4 | 94.6 % | 24.0 % | 0.0 % | 1.8 % | 0.0 % | 0.07/0.50 | 92.3 % | 0.3 % | roads | [crop](photo-audit/x40_y-17.jpg) |
| 441 | x1_y-16 | river-forest | 1.694 | 0.76 | 4,4 | 88.3 % | 29.6 % | 0.0 % | 1.4 % | 0.0 % | - | 77.2 % | 0.0 % | - |  |
| 442 | x5_y1 | inner-ring | 1.694 | 0.64 | 4,8 | 86.8 % | 40.1 % | 0.0 % | 10.5 % | 0.0 % | 0.70/0.90 | 89.0 % | 17.2 % | - |  |
| 443 | x13_y-10 | outer | 1.694 | 0.70 | 8,4 | 92.2 % | 28.6 % | 0.0 % | 1.4 % | 0.0 % | 0.29/0.66 | 88.1 % | 1.0 % | roads | [crop](photo-audit/x13_y-10.jpg) |
| 444 | x41_y-15 | outer | 1.693 | 0.57 | 8,8 | 95.6 % | 18.3 % | 0.0 % | 11.7 % | 0.0 % | 0.57/0.89 | 94.6 % | 0.2 % | classes | [crop](photo-audit/x41_y-15.jpg) |
| 445 | x-63_y-12 | outer | 1.692 | 0.75 | 4,4 | 100.0 % | 10.4 % | 0.0 % | 2.5 % | 0.0 % | 0.33/0.82 | 100.0 % | 0.1 % | classes, roads | [crop](photo-audit/x-63_y-12.jpg) |
| 446 | x38_y-12 | outer | 1.692 | 0.69 | 8,4 | 96.4 % | 22.3 % | 0.0 % | 2.7 % | 0.0 % | 0.46/0.89 | 92.3 % | 0.9 % | - |  |
| 447 | x-61_y-10 | outer | 1.692 | 0.76 | 4,4 | 99.9 % | 10.2 % | 0.0 % | 1.1 % | 0.0 % | 0.26/0.79 | 99.6 % | 0.1 % | classes, roads | [crop](photo-audit/x-61_y-10.jpg) |
| 448 | x17_y-7 | outer | 1.688 | 0.33 | 8,-4 | 93.4 % | 37.8 % | 0.0 % | 0.3 % | 0.0 % | - | 91.3 % | 0.0 % | - |  |
| 449 | x5_y-6 | inner-ring | 1.687 | 0.77 | 4,8 | 92.1 % | 35.1 % | 0.1 % | 1.4 % | 0.0 % | 0.49/0.80 | 74.7 % | 12.6 % | - |  |
| 450 | x-21_y-7 | outer | 1.687 | 0.35 | -4,-4 | 91.8 % | 35.1 % | 0.0 % | 0.0 % | 0.0 % | - | 90.8 % | 1.7 % | - |  |
| 451 | x-16_y1 | inner-ring | 1.686 | 0.67 | 4,4 | 85.8 % | 31.4 % | 0.0 % | 9.8 % | 0.0 % | 0.87/0.97 | 90.8 % | 24.7 % | - |  |
| 452 | x-45_y-17 | outer | 1.686 | 0.38 | 0,-8 | 99.7 % | 13.1 % | 0.0 % | 3.8 % | 0.0 % | - | 99.8 % | 0.0 % | classes | [crop](photo-audit/x-45_y-17.jpg) |
| 453 | x39_y-5 | outer | 1.686 | 0.77 | 4,4 | 92.2 % | 26.6 % | 0.0 % | 2.9 % | 0.0 % | 0.65/0.90 | 85.5 % | 6.0 % | - |  |
| 454 | x-54_y-6 | outer | 1.685 | 0.88 | 4,4 | 98.9 % | 18.6 % | 0.0 % | 3.3 % | 0.0 % | 0.35/0.89 | 96.5 % | 4.0 % | classes | [crop](photo-audit/x-54_y-6.jpg) |
| 455 | x-5_y-8 | outer | 1.684 | 0.34 | 20,8 | 98.6 % | 19.9 % | 0.0 % | 0.6 % | 0.0 % | - | 98.4 % | 0.0 % | classes | [crop](photo-audit/x-5_y-8.jpg) |
| 456 | x24_y-5 | outer | 1.684 | 0.26 | 0,-4 | 97.8 % | 38.8 % | 0.0 % | 0.1 % | 0.0 % | 0.19/0.23 | 96.7 % | 0.0 % | - |  |
| 457 | x-19_y-2 | inner-ring | 1.682 | 0.67 | 0,-4 | 92.8 % | 25.7 % | 0.0 % | 3.2 % | 0.0 % | 0.44/0.76 | 91.3 % | 2.5 % | - |  |
| 458 | x-50_y-11 | outer | 1.680 | 0.45 | 4,0 | 99.0 % | 10.9 % | 0.0 % | 8.0 % | 0.0 % | - | 98.8 % | 0.0 % | classes | [crop](photo-audit/x-50_y-11.jpg) |
| 459 | x-53_y-6 | outer | 1.677 | 0.79 | 4,4 | 95.8 % | 24.1 % | 0.0 % | 1.0 % | 0.0 % | 0.40/0.88 | 91.3 % | 2.1 % | - |  |
| 460 | x-61_y-7 | outer | 1.676 | 0.81 | 4,4 | 99.1 % | 15.1 % | 0.0 % | 1.3 % | 0.0 % | 0.26/0.82 | 99.1 % | 1.6 % | classes, roads | [crop](photo-audit/x-61_y-7.jpg) |
| 461 | x22_y-17 | outer | 1.675 | 0.65 | 4,4 | 99.0 % | 11.8 % | 0.0 % | 4.3 % | 0.0 % | 0.52/0.86 | 98.0 % | 1.5 % | classes | [crop](photo-audit/x22_y-17.jpg) |
| 462 | x39_y-15 | outer | 1.675 | 0.51 | 0,0 | 97.7 % | 15.4 % | 0.0 % | 12.0 % | 0.0 % | - | 95.6 % | 0.1 % | classes | [crop](photo-audit/x39_y-15.jpg) |
| 463 | x-61_y-8 | outer | 1.674 | 0.81 | 4,4 | 99.6 % | 13.2 % | 0.0 % | 0.6 % | 0.0 % | 0.23/0.79 | 99.2 % | 1.0 % | classes, roads | [crop](photo-audit/x-61_y-8.jpg) |
| 464 | x-3_y-7 | river-forest | 1.673 | 0.68 | 0,-4 | 87.0 % | 34.2 % | 0.0 % | 0.0 % | 0.0 % | - | 74.5 % | 0.0 % | - |  |
| 465 | x-36_y-2 | inner-ring | 1.673 | 0.70 | 0,0 | 90.6 % | 26.6 % | 0.0 % | 1.4 % | 0.0 % | 0.82/0.91 | 78.6 % | 6.9 % | - |  |
| 466 | x-19_y1 | inner-ring | 1.672 | 0.73 | 4,8 | 88.1 % | 25.6 % | 0.0 % | 9.4 % | 0.0 % | 0.61/0.85 | 95.6 % | 32.0 % | - |  |
| 467 | x-62_y-17 | outer | 1.671 | 0.84 | 4,4 | 98.1 % | 16.4 % | 0.0 % | 1.5 % | 0.0 % | 0.23/0.76 | 97.6 % | 5.1 % | classes, roads | [crop](photo-audit/x-62_y-17.jpg) |
| 468 | x-60_y-7 | outer | 1.671 | 0.81 | 4,4 | 99.0 % | 13.3 % | 0.0 % | 1.7 % | 0.0 % | 0.20/0.71 | 98.6 % | 3.8 % | classes, roads | [crop](photo-audit/x-60_y-7.jpg) |
| 469 | x-56_y-9 | outer | 1.670 | 0.75 | 4,4 | 99.7 % | 12.2 % | 0.0 % | 3.2 % | 0.0 % | 0.40/0.83 | 99.3 % | 0.1 % | classes | [crop](photo-audit/x-56_y-9.jpg) |
| 470 | x-61_y-3 | south-strip | 1.670 | 0.75 | 4,4 | 96.9 % | 20.7 % | 0.0 % | 1.3 % | 0.0 % | 0.37/0.90 | 97.1 % | 0.9 % | - |  |
| 471 | x-52_y-5 | river-forest | 1.669 | 0.58 | 4,8 | 90.4 % | 31.0 % | 0.0 % | 2.8 % | 0.0 % | 0.48/0.68 | 85.7 % | 2.6 % | - |  |
| 472 | x13_y-15 | outer | 1.669 | 0.82 | 4,4 | 98.6 % | 18.5 % | 0.0 % | 5.2 % | 0.0 % | 0.15/0.67 | 97.9 % | 11.4 % | classes, roads | [crop](photo-audit/x13_y-15.jpg) |
| 473 | x19_y-4 | river-forest | 1.669 | 0.74 | 0,4 | 91.7 % | 34.8 % | 0.0 % | 0.0 % | 0.0 % | 0.30/0.74 | 86.9 % | 0.1 % | roads | [crop](photo-audit/x19_y-4.jpg) |
| 474 | x-60_y-4 | river-forest | 1.669 | 0.66 | 8,4 | 99.4 % | 19.1 % | 0.0 % | 2.3 % | 0.0 % | 0.27/0.87 | 98.9 % | 1.9 % | classes, roads | [crop](photo-audit/x-60_y-4.jpg) |
| 475 | x21_y-3 | inner-ring | 1.666 | 0.37 | 8,0 | 91.3 % | 39.7 % | 0.0 % | 0.3 % | 0.0 % | 0.79/0.63 | 88.4 % | 0.0 % | - |  |
| 476 | x-21_y-14 | outer | 1.665 | 0.37 | 4,4 | 99.9 % | 31.3 % | 0.0 % | 3.4 % | 0.0 % | 0.28/0.56 | 99.3 % | 1.2 % | roads | [crop](photo-audit/x-21_y-14.jpg) |
| 477 | x-57_y-10 | outer | 1.664 | 0.81 | 4,4 | 99.9 % | 10.8 % | 0.0 % | 1.4 % | 0.0 % | 0.25/0.74 | 100.0 % | 0.1 % | classes, roads | [crop](photo-audit/x-57_y-10.jpg) |
| 478 | x-61_y2 | south-strip | 1.663 | 0.69 | 8,8 | 93.8 % | 26.0 % | 0.0 % | 3.3 % | 0.0 % | 0.40/0.78 | 91.0 % | 9.5 % | - |  |
| 479 | x26_y-10 | outer | 1.663 | 0.55 | 4,4 | 90.9 % | 21.3 % | 0.0 % | 4.9 % | 0.0 % | - | 90.1 % | 0.5 % | - |  |
| 480 | x1_y-7 | river-forest | 1.662 | 0.63 | 4,4 | 92.3 % | 14.8 % | 0.0 % | 0.8 % | 0.0 % | 0.70/0.82 | 85.7 % | 0.5 % | classes | [crop](photo-audit/x1_y-7.jpg) |
| 481 | x-54_y-5 | river-forest | 1.661 | 0.73 | 4,4 | 97.6 % | 23.1 % | 0.0 % | 1.8 % | 0.0 % | 0.24/0.82 | 96.2 % | 3.3 % | roads | [crop](photo-audit/x-54_y-5.jpg) |
| 482 | x-48_y-4 | river-forest | 1.661 | 0.64 | 0,-4 | 86.3 % | 29.5 % | 0.0 % | 0.3 % | 0.0 % | - | 82.3 % | 0.1 % | - |  |
| 483 | x12_y-17 | outer | 1.660 | 0.81 | 4,4 | 93.3 % | 29.8 % | 0.0 % | 9.6 % | 0.0 % | - | 82.0 % | 9.4 % | - |  |
| 484 | x-54_y-4 | river-forest | 1.660 | 0.71 | 4,4 | 95.2 % | 26.1 % | 0.0 % | 0.9 % | 0.0 % | 0.34/0.74 | 88.6 % | 1.9 % | roads | [crop](photo-audit/x-54_y-4.jpg) |
| 485 | x-27_y-7 | outer | 1.655 | 0.21 | 8,4 | 99.5 % | 44.4 % | 0.0 % | 0.0 % | 0.0 % | - | 99.3 % | 0.0 % | structure | [crop](photo-audit/x-27_y-7.jpg) |
| 486 | x18_y-12 | outer | 1.655 | 0.75 | 4,4 | 98.9 % | 9.2 % | 0.0 % | 10.8 % | 0.0 % | - | 98.7 % | 1.0 % | classes | [crop](photo-audit/x18_y-12.jpg) |
| 487 | x3_y-3 | inner-ring | 1.654 | 0.77 | 4,0 | 94.8 % | 18.4 % | 0.0 % | 0.9 % | 0.0 % | 0.65/0.84 | 87.3 % | 0.8 % | classes | [crop](photo-audit/x3_y-3.jpg) |
| 488 | x-63_y-2 | south-strip | 1.653 | 0.70 | 4,4 | 98.1 % | 18.4 % | 0.0 % | 2.3 % | 0.0 % | 0.41/0.89 | 97.9 % | 1.3 % | classes | [crop](photo-audit/x-63_y-2.jpg) |
| 489 | x2_y-12 | river-forest | 1.652 | 0.56 | 0,-4 | 88.6 % | 26.1 % | 0.0 % | 0.5 % | 0.0 % | - | 82.5 % | 0.0 % | - |  |
| 490 | x33_y-5 | outer | 1.652 | 0.76 | 0,-4 | 86.7 % | 30.3 % | 0.0 % | 0.1 % | 0.0 % | - | 81.4 % | 0.0 % | - |  |
| 491 | x-61_y-13 | outer | 1.651 | 0.71 | 4,4 | 98.0 % | 14.1 % | 0.0 % | 1.4 % | 0.0 % | 0.36/0.79 | 97.3 % | 3.0 % | classes | [crop](photo-audit/x-61_y-13.jpg) |
| 492 | x15_y-10 | outer | 1.650 | 0.77 | 4,4 | 93.9 % | 28.1 % | 0.0 % | 0.5 % | 0.0 % | 0.20/0.60 | 89.7 % | 1.4 % | roads | [crop](photo-audit/x15_y-10.jpg) |
| 493 | x40_y-4 | outer | 1.650 | 0.72 | 4,4 | 94.6 % | 21.5 % | 0.0 % | 2.3 % | 0.0 % | 0.53/0.85 | 94.0 % | 1.7 % | - |  |
| 494 | x-43_y-2 | south-strip | 1.650 | 0.80 | 4,8 | 91.0 % | 21.8 % | 0.0 % | 0.8 % | 0.0 % | 0.59/0.67 | 84.9 % | 3.4 % | - |  |
| 495 | x16_y-10 | outer | 1.649 | 0.30 | 8,-4 | 96.0 % | 39.9 % | 0.6 % | 0.3 % | 0.0 % | 0.32/0.25 | 95.6 % | 0.2 % | - |  |
| 496 | x2_y-3 | inner-ring | 1.648 | 0.73 | 0,0 | 91.9 % | 19.9 % | 0.0 % | 0.3 % | 0.0 % | 0.66/0.84 | 87.6 % | 7.2 % | classes | [crop](photo-audit/x2_y-3.jpg) |
| 497 | x-36_y-16 | outer | 1.647 | 0.41 | 4,4 | 98.1 % | 30.0 % | 0.1 % | 0.8 % | 0.0 % | 0.23/0.62 | 98.1 % | 0.2 % | roads | [crop](photo-audit/x-36_y-16.jpg) |
| 498 | x-47_y-1 | south-strip | 1.645 | 0.72 | 4,4 | 95.8 % | 26.8 % | 0.0 % | 1.5 % | 0.0 % | 0.49/0.85 | 85.8 % | 4.7 % | - |  |
| 499 | x5_y-9 | river-forest | 1.644 | 0.60 | 0,0 | 94.9 % | 22.2 % | 0.0 % | 2.4 % | 0.0 % | 0.32/0.80 | 92.0 % | 20.6 % | roads | [crop](photo-audit/x5_y-9.jpg) |
| 500 | x30_y-11 | outer | 1.644 | 0.87 | 8,4 | 88.6 % | 25.0 % | 0.0 % | 1.5 % | 0.0 % | - | 86.4 % | 0.1 % | - |  |
| 501 | x27_y-9 | outer | 1.639 | 0.39 | 0,0 | 93.6 % | 32.1 % | 0.0 % | 2.4 % | 0.0 % | - | 93.8 % | 0.0 % | - |  |
| 502 | x23_y-12 | outer | 1.639 | 0.82 | 4,4 | 87.8 % | 23.1 % | 0.0 % | 0.3 % | 0.0 % | - | 87.8 % | 0.2 % | - |  |
| 503 | x-55_y-6 | outer | 1.639 | 0.84 | 4,4 | 98.5 % | 26.0 % | 0.0 % | 2.4 % | 0.0 % | 0.44/0.91 | 89.0 % | 5.2 % | - |  |
| 504 | x-21_y-12 | outer | 1.638 | 0.28 | 4,8 | 100.0 % | 29.9 % | 0.0 % | 0.1 % | 0.0 % | - | 99.9 % | 0.1 % | - |  |
| 505 | x-18_y-9 | outer | 1.637 | 0.45 | 0,0 | 90.1 % | 32.9 % | 0.0 % | 2.3 % | 0.0 % | 0.53/0.48 | 85.9 % | 2.3 % | - |  |
| 506 | x-55_y-5 | river-forest | 1.636 | 0.72 | 4,4 | 97.0 % | 28.0 % | 0.0 % | 1.3 % | 0.0 % | 0.25/0.88 | 97.2 % | 2.4 % | roads | [crop](photo-audit/x-55_y-5.jpg) |
| 507 | x17_y-8 | outer | 1.635 | 0.38 | 4,-4 | 91.6 % | 37.9 % | 0.1 % | 0.0 % | 0.0 % | - | 90.1 % | 0.0 % | - |  |
| 508 | x-3_y-16 | outer | 1.635 | 0.75 | 4,4 | 89.3 % | 35.1 % | 0.0 % | 0.8 % | 0.0 % | 0.34/0.55 | 82.9 % | 3.9 % | roads | [crop](photo-audit/x-3_y-16.jpg) |
| 509 | x39_y-7 | outer | 1.634 | 0.69 | -4,-4 | 91.4 % | 24.4 % | 0.0 % | 4.7 % | 0.0 % | - | 86.7 % | 4.2 % | - |  |
| 510 | x39_y-4 | outer | 1.634 | 0.76 | 4,4 | 90.3 % | 23.7 % | 0.0 % | 2.0 % | 0.0 % | 0.63/0.61 | 85.7 % | 1.3 % | - |  |
| 511 | x24_y-3 | river-forest | 1.633 | 0.46 | -4,-8 | 89.3 % | 31.9 % | 0.0 % | 0.0 % | 0.0 % | 0.00/0.06 | 88.0 % | 0.0 % | - |  |
| 512 | x29_y-15 | outer | 1.633 | 0.81 | 4,4 | 99.7 % | 19.0 % | 0.0 % | 0.3 % | 0.0 % | 0.17/0.78 | 99.0 % | 0.8 % | classes, roads | [crop](photo-audit/x29_y-15.jpg) |
| 513 | x-51_y-15 | outer | 1.632 | 0.46 | 8,4 | 100.0 % | 11.6 % | 0.0 % | 7.9 % | 0.0 % | - | 100.0 % | 0.0 % | classes | [crop](photo-audit/x-51_y-15.jpg) |
| 514 | x4_y-4 | inner-ring | 1.631 | 0.81 | 4,4 | 92.6 % | 37.5 % | 0.0 % | 2.4 % | 0.0 % | 0.78/0.86 | 70.1 % | 5.9 % | - |  |
| 515 | x-40_y-5 | river-forest | 1.631 | 0.39 | 8,12 | 97.4 % | 34.3 % | 0.1 % | 2.7 % | 0.0 % | 0.48/0.73 | 95.2 % | 4.7 % | - |  |
| 516 | x17_y-14 | outer | 1.631 | 0.54 | 8,4 | 100.0 % | 6.9 % | 0.0 % | 10.2 % | 0.0 % | - | 100.0 % | 0.9 % | classes | [crop](photo-audit/x17_y-14.jpg) |
| 517 | x-48_y-15 | outer | 1.630 | 0.54 | 0,-4 | 97.1 % | 9.9 % | 0.0 % | 7.3 % | 0.0 % | 0.33/0.82 | 97.4 % | 0.0 % | classes | [crop](photo-audit/x-48_y-15.jpg) |
| 518 | x-29_y-16 | outer | 1.630 | 0.35 | 12,8 | 97.7 % | 34.5 % | 0.0 % | 1.1 % | 0.0 % | 0.37/0.54 | 97.0 % | 0.4 % | - |  |
| 519 | x24_y-8 | outer | 1.627 | 0.48 | 0,-12 | 84.4 % | 36.9 % | 0.0 % | 0.0 % | 0.0 % | - | 85.8 % | 0.0 % | - |  |
| 520 | x22_y-13 | outer | 1.627 | 0.76 | 4,4 | 92.2 % | 18.4 % | 0.0 % | 3.2 % | 0.0 % | - | 90.9 % | 0.0 % | classes | [crop](photo-audit/x22_y-13.jpg) |
| 521 | x29_y-13 | outer | 1.626 | 0.77 | 0,-4 | 87.7 % | 25.7 % | 0.0 % | 0.0 % | 0.0 % | - | 86.3 % | 0.0 % | - |  |
| 522 | x-47_y-5 | river-forest | 1.626 | 0.65 | 0,-4 | 87.1 % | 33.0 % | 0.0 % | 0.8 % | 0.0 % | 0.72/0.72 | 81.7 % | 0.2 % | - |  |
| 523 | x-26_y-13 | outer | 1.625 | 0.27 | 8,0 | 98.9 % | 39.7 % | 0.0 % | 1.0 % | 0.0 % | - | 99.0 % | 0.0 % | - |  |
| 524 | x-46_y-13 | outer | 1.625 | 0.66 | 4,4 | 95.8 % | 31.6 % | 0.0 % | 0.3 % | 0.0 % | 0.11/0.73 | 95.0 % | 1.2 % | roads | [crop](photo-audit/x-46_y-13.jpg) |
| 525 | x-34_y-16 | outer | 1.624 | 0.38 | 4,8 | 99.7 % | 32.9 % | 0.0 % | 4.5 % | 0.0 % | 0.38/0.60 | 99.6 % | 0.3 % | - |  |
| 526 | x-53_y-3 | south-strip | 1.623 | 0.75 | 0,0 | 94.5 % | 29.3 % | 0.0 % | 1.4 % | 0.0 % | 0.43/0.82 | 90.5 % | 2.1 % | - |  |
| 527 | x-60_y3 | south-strip | 1.623 | 0.61 | 8,8 | 95.0 % | 15.8 % | 0.0 % | 2.4 % | 0.0 % | 0.46/0.66 | 95.1 % | 2.9 % | classes | [crop](photo-audit/x-60_y3.jpg) |
| 528 | x22_y-15 | outer | 1.623 | 0.63 | 4,8 | 95.9 % | 19.8 % | 0.0 % | 9.6 % | 0.0 % | - | 94.8 % | 0.9 % | classes | [crop](photo-audit/x22_y-15.jpg) |
| 529 | x18_y-9 | outer | 1.620 | 0.44 | 4,-4 | 97.2 % | 23.3 % | 0.0 % | 0.0 % | 0.0 % | 0.12/0.36 | 95.2 % | 0.0 % | roads | [crop](photo-audit/x18_y-9.jpg) |
| 530 | x-58_y-12 | outer | 1.619 | 0.79 | 4,4 | 99.6 % | 9.7 % | 0.0 % | 0.6 % | 0.0 % | 0.10/0.49 | 99.7 % | 0.2 % | classes, roads | [crop](photo-audit/x-58_y-12.jpg) |
| 531 | x23_y-9 | outer | 1.619 | 0.37 | 4,0 | 92.1 % | 37.5 % | 0.0 % | 0.1 % | 0.0 % | - | 91.9 % | 0.0 % | - |  |
| 532 | x11_y-5 | river-forest | 1.619 | 0.61 | 4,4 | 87.7 % | 25.3 % | 0.0 % | 0.0 % | 0.0 % | - | 86.9 % | 1.1 % | - |  |
| 533 | x33_y-11 | outer | 1.618 | 0.74 | 4,4 | 99.4 % | 20.7 % | 0.0 % | 0.3 % | 0.0 % | 0.20/0.80 | 99.2 % | 0.3 % | roads | [crop](photo-audit/x33_y-11.jpg) |
| 534 | x24_y-14 | outer | 1.618 | 0.86 | 4,4 | 91.3 % | 21.4 % | 0.0 % | 0.5 % | 0.0 % | - | 85.2 % | 0.1 % | - |  |
| 535 | x5_y-7 | inner-ring | 1.617 | 0.73 | 0,4 | 98.2 % | 35.7 % | 0.0 % | 4.0 % | 0.0 % | 0.18/0.81 | 90.2 % | 10.6 % | roads | [crop](photo-audit/x5_y-7.jpg) |
| 536 | x-56_y-17 | outer | 1.617 | 0.50 | 4,4 | 98.5 % | 12.7 % | 0.0 % | 10.0 % | 0.0 % | - | 98.5 % | 0.0 % | classes | [crop](photo-audit/x-56_y-17.jpg) |
| 537 | x20_y-14 | outer | 1.616 | 0.44 | 4,4 | 99.4 % | 11.9 % | 0.0 % | 5.9 % | 0.0 % | - | 98.5 % | 5.0 % | classes | [crop](photo-audit/x20_y-14.jpg) |
| 538 | x10_y-15 | outer | 1.616 | 0.72 | 4,4 | 93.3 % | 17.2 % | 0.0 % | 4.5 % | 0.0 % | - | 91.5 % | 4.0 % | classes | [crop](photo-audit/x10_y-15.jpg) |
| 539 | x-47_y-4 | river-forest | 1.616 | 0.83 | 0,0 | 92.9 % | 24.2 % | 0.0 % | 2.3 % | 0.0 % | 0.58/0.74 | 90.6 % | 0.4 % | - |  |
| 540 | x-61_y-9 | outer | 1.616 | 0.81 | 4,4 | 100.0 % | 14.0 % | 0.0 % | 0.8 % | 0.0 % | 0.24/0.72 | 99.8 % | 0.4 % | classes, roads | [crop](photo-audit/x-61_y-9.jpg) |
| 541 | x16_y-3 | inner-ring | 1.616 | 0.85 | 0,0 | 87.1 % | 45.9 % | 0.0 % | 0.1 % | 0.0 % | 0.56/0.72 | 76.9 % | 0.0 % | - |  |
| 542 | x27_y-6 | outer | 1.615 | 0.73 | 0,-4 | 91.0 % | 20.7 % | 0.0 % | 0.0 % | 0.0 % | - | 85.7 % | 0.2 % | - |  |
| 543 | x18_y-17 | outer | 1.615 | 0.60 | 4,8 | 97.8 % | 23.9 % | 0.0 % | 6.0 % | 0.0 % | 0.40/0.76 | 95.7 % | 7.5 % | - |  |
| 544 | x-36_y-10 | outer | 1.613 | 0.28 | 0,-4 | 97.8 % | 40.8 % | 0.0 % | 0.5 % | 0.0 % | - | 97.2 % | 0.2 % | - |  |
| 545 | x5_y-13 | outer | 1.612 | 0.65 | 0,-4 | 86.8 % | 35.3 % | 0.0 % | 1.8 % | 0.0 % | - | 83.2 % | 0.6 % | - |  |
| 546 | x15_y-15 | outer | 1.611 | 0.60 | 4,8 | 100.0 % | 31.3 % | 0.0 % | 19.5 % | 0.0 % | 0.30/0.70 | 99.8 % | 33.8 % | missing, roads | [crop](photo-audit/x15_y-15.jpg) |
| 547 | x0_y1 | centro | 1.611 | 0.71 | 4,8 | 86.8 % | 48.2 % | 0.0 % | 9.6 % | 0.0 % | 0.86/0.90 | 82.3 % | 11.7 % | - |  |
| 548 | x-26_y-7 | outer | 1.610 | 0.29 | 12,4 | 96.9 % | 40.2 % | 0.0 % | 0.1 % | 0.0 % | - | 97.7 % | 0.0 % | - |  |
| 549 | x37_y-9 | outer | 1.609 | 0.82 | 4,4 | 98.3 % | 16.6 % | 0.0 % | 0.3 % | 0.0 % | 0.44/0.85 | 96.7 % | 0.5 % | classes | [crop](photo-audit/x37_y-9.jpg) |
| 550 | x-1_y-13 | river-forest | 1.609 | 0.29 | 4,4 | 99.1 % | 37.1 % | 0.0 % | 0.4 % | 0.0 % | 0.37/0.42 | 98.9 % | 0.3 % | - |  |
| 551 | x-24_y-7 | outer | 1.608 | 0.30 | 0,0 | 98.6 % | 32.3 % | 0.0 % | 0.0 % | 0.0 % | - | 98.7 % | 0.0 % | - |  |
| 552 | x-53_y-7 | outer | 1.608 | 0.83 | 4,4 | 99.3 % | 20.4 % | 0.0 % | 0.4 % | 0.0 % | 0.25/0.81 | 98.9 % | 0.9 % | roads | [crop](photo-audit/x-53_y-7.jpg) |
| 553 | x29_y-11 | outer | 1.607 | 0.55 | 4,4 | 88.6 % | 28.0 % | 0.0 % | 1.0 % | 0.0 % | - | 86.0 % | 0.2 % | - |  |
| 554 | x29_y-12 | outer | 1.607 | 0.50 | 0,-4 | 90.0 % | 22.7 % | 0.0 % | 1.0 % | 0.0 % | - | 88.2 % | 1.2 % | - |  |
| 555 | x37_y-17 | outer | 1.607 | 0.74 | 4,4 | 95.3 % | 19.8 % | 0.0 % | 1.1 % | 0.0 % | 0.49/0.72 | 92.5 % | 0.2 % | classes | [crop](photo-audit/x37_y-17.jpg) |
| 556 | x-35_y-7 | outer | 1.606 | 0.36 | 8,4 | 95.8 % | 32.4 % | 0.0 % | 0.5 % | 0.0 % | - | 94.0 % | 0.0 % | - |  |
| 557 | x-47_y2 | south-strip | 1.605 | 0.72 | 4,8 | 92.2 % | 27.0 % | 0.0 % | 0.8 % | 0.0 % | 0.73/0.89 | 84.4 % | 6.3 % | - |  |
| 558 | x-19_y-8 | outer | 1.605 | 0.72 | 4,4 | 98.4 % | 26.6 % | 0.0 % | 4.0 % | 0.0 % | 0.14/0.68 | 98.0 % | 5.5 % | roads | [crop](photo-audit/x-19_y-8.jpg) |
| 559 | x28_y-4 | outer | 1.604 | 0.74 | 8,4 | 89.1 % | 38.6 % | 0.0 % | 0.1 % | 0.0 % | 0.53/0.72 | 82.1 % | 0.4 % | - |  |
| 560 | x33_y0 | inner-ring | 1.603 | 0.79 | 4,4 | 90.6 % | 45.0 % | 0.0 % | 0.8 % | 0.0 % | 0.54/0.82 | 77.4 % | 2.9 % | - |  |
| 561 | x-9_y-16 | outer | 1.603 | 0.53 | 4,4 | 92.4 % | 29.6 % | 0.0 % | 1.8 % | 0.0 % | 0.31/0.56 | 91.1 % | 0.8 % | roads | [crop](photo-audit/x-9_y-16.jpg) |
| 562 | x29_y-3 | river-forest | 1.602 | 0.69 | 0,4 | 93.2 % | 33.8 % | 0.0 % | 0.9 % | 0.0 % | 0.66/0.89 | 82.3 % | 1.3 % | - |  |
| 563 | x-64_y-2 | outer | 1.601 | 0.78 | 4,4 | 99.3 % | 17.1 % | 0.0 % | 1.8 % | 0.0 % | 0.47/0.92 | 99.8 % | 0.2 % | classes | [crop](photo-audit/x-64_y-2.jpg) |
| 564 | x-6_y0 | sonhos-boca | 1.601 | 0.70 | 0,-4 | 93.2 % | 30.9 % | 0.0 % | 0.8 % | 0.0 % | 0.11/0.49 | 90.2 % | 5.5 % | roads | [crop](photo-audit/x-6_y0.jpg) |
| 565 | x27_y-11 | outer | 1.600 | 0.67 | 0,-4 | 87.2 % | 29.1 % | 0.0 % | 0.3 % | 0.0 % | - | 87.0 % | 0.0 % | - |  |
| 566 | x37_y-8 | outer | 1.600 | 0.67 | 4,4 | 95.8 % | 19.3 % | 0.0 % | 1.7 % | 0.0 % | 0.60/0.78 | 90.5 % | 1.7 % | classes | [crop](photo-audit/x37_y-8.jpg) |
| 567 | x-57_y-5 | outer | 1.600 | 0.81 | 4,4 | 99.4 % | 19.6 % | 0.0 % | 1.0 % | 0.0 % | 0.35/0.90 | 99.7 % | 2.5 % | classes | [crop](photo-audit/x-57_y-5.jpg) |
| 568 | x-16_y-11 | outer | 1.599 | 0.38 | 8,4 | 98.1 % | 26.1 % | 0.0 % | 2.3 % | 0.0 % | 0.98/1.00 | 96.3 % | 0.7 % | - |  |
| 569 | x-13_y-14 | outer | 1.598 | 0.70 | 4,4 | 96.9 % | 29.5 % | 0.0 % | 5.1 % | 0.0 % | 0.26/0.66 | 93.8 % | 6.8 % | roads | [crop](photo-audit/x-13_y-14.jpg) |
| 570 | x16_y-12 | outer | 1.597 | 0.56 | 4,4 | 100.0 % | 14.6 % | 0.0 % | 8.9 % | 0.0 % | 0.72/0.91 | 100.0 % | 6.3 % | classes | [crop](photo-audit/x16_y-12.jpg) |
| 571 | x-59_y-5 | outer | 1.597 | 0.68 | 4,4 | 99.9 % | 20.0 % | 0.0 % | 3.2 % | 0.0 % | 0.41/0.88 | 100.0 % | 1.6 % | - |  |
| 572 | x13_y-11 | outer | 1.597 | 0.74 | 8,4 | 96.7 % | 27.2 % | 0.0 % | 1.4 % | 0.0 % | 0.24/0.73 | 95.6 % | 2.6 % | roads | [crop](photo-audit/x13_y-11.jpg) |
| 573 | x27_y-14 | outer | 1.594 | 0.83 | 4,4 | 88.3 % | 25.6 % | 0.0 % | 0.1 % | 0.0 % | - | 88.6 % | 0.1 % | - |  |
| 574 | x28_y-15 | outer | 1.593 | 0.61 | 4,4 | 98.6 % | 21.1 % | 0.0 % | 0.9 % | 0.0 % | 0.37/0.87 | 99.0 % | 0.1 % | - |  |
| 575 | x-21_y-5 | inner-ring | 1.593 | 0.30 | 8,4 | 99.1 % | 38.8 % | 0.0 % | 1.9 % | 0.1 % | - | 98.9 % | 0.1 % | - |  |
| 576 | x-1_y-15 | outer | 1.592 | 0.70 | 0,-4 | 89.5 % | 35.1 % | 0.0 % | 0.8 % | 0.0 % | 1.00/1.00 | 77.4 % | 1.6 % | - |  |
| 577 | x-46_y-4 | river-forest | 1.592 | 0.65 | 4,4 | 95.7 % | 22.5 % | 0.0 % | 1.0 % | 0.0 % | 0.58/0.78 | 86.7 % | 3.8 % | - |  |
| 578 | x16_y-14 | outer | 1.591 | 0.76 | 8,4 | 100.0 % | 30.7 % | 0.0 % | 17.7 % | 0.0 % | 0.44/0.78 | 100.0 % | 25.6 % | missing | [crop](photo-audit/x16_y-14.jpg) |
| 579 | x27_y-4 | outer | 1.591 | 0.80 | 4,4 | 92.8 % | 34.6 % | 0.0 % | 0.0 % | 0.0 % | 0.53/0.81 | 84.7 % | 0.5 % | - |  |
| 580 | x-56_y3 | south-strip | 1.590 | 0.73 | 4,8 | 93.8 % | 35.6 % | 0.0 % | 1.0 % | 0.0 % | 0.85/0.98 | 72.6 % | 6.9 % | - |  |
| 581 | x-48_y-13 | outer | 1.590 | 0.45 | 4,0 | 99.7 % | 8.9 % | 0.0 % | 3.1 % | 0.0 % | - | 99.6 % | 0.0 % | classes | [crop](photo-audit/x-48_y-13.jpg) |
| 582 | x-55_y-4 | river-forest | 1.589 | 0.77 | 4,4 | 98.6 % | 22.9 % | 0.0 % | 0.6 % | 0.0 % | 0.37/0.90 | 97.2 % | 3.5 % | - |  |
| 583 | x-55_y-12 | outer | 1.588 | 0.62 | 4,4 | 98.9 % | 13.5 % | 0.0 % | 9.4 % | 0.0 % | - | 98.8 % | 0.0 % | classes | [crop](photo-audit/x-55_y-12.jpg) |
| 584 | x25_y-13 | outer | 1.588 | 0.62 | 4,4 | 89.8 % | 27.9 % | 0.0 % | 1.8 % | 0.0 % | - | 87.3 % | 0.0 % | - |  |
| 585 | x-1_y-10 | river-forest | 1.588 | 0.73 | 0,-4 | 89.5 % | 35.9 % | 0.0 % | 0.4 % | 0.0 % | - | 77.1 % | 0.0 % | - |  |
| 586 | x-33_y-13 | outer | 1.587 | 0.63 | 4,4 | 92.0 % | 34.1 % | 0.1 % | 0.5 % | 0.0 % | 0.27/0.58 | 90.1 % | 0.4 % | roads | [crop](photo-audit/x-33_y-13.jpg) |
| 587 | x-10_y-16 | outer | 1.587 | 0.77 | 4,4 | 92.8 % | 34.6 % | 0.0 % | 0.8 % | 0.0 % | 0.27/0.57 | 85.7 % | 3.9 % | roads | [crop](photo-audit/x-10_y-16.jpg) |
| 588 | x35_y-10 | outer | 1.586 | 0.83 | 4,4 | 100.0 % | 17.1 % | 0.0 % | 0.3 % | 0.0 % | 0.30/0.81 | 99.8 % | 1.0 % | classes, roads | [crop](photo-audit/x35_y-10.jpg) |
| 589 | x-59_y-2 | south-strip | 1.585 | 0.77 | 4,4 | 96.9 % | 29.6 % | 0.0 % | 1.5 % | 0.0 % | 0.46/0.90 | 91.6 % | 3.1 % | - |  |
| 590 | x-7_y-16 | outer | 1.584 | 0.61 | 4,8 | 94.3 % | 26.1 % | 0.0 % | 2.8 % | 0.0 % | 0.40/0.61 | 92.7 % | 0.8 % | - |  |
| 591 | x-48_y0 | south-strip | 1.582 | 0.76 | 4,8 | 90.1 % | 35.9 % | 0.0 % | 1.3 % | 0.0 % | 0.73/0.92 | 86.7 % | 1.4 % | - |  |
| 592 | x-16_y-16 | outer | 1.581 | 0.41 | 4,8 | 95.8 % | 31.9 % | 0.0 % | 3.2 % | 0.0 % | 0.34/0.45 | 95.9 % | 4.2 % | - |  |
| 593 | x-2_y-16 | outer | 1.581 | 0.71 | 4,4 | 90.6 % | 28.3 % | 0.0 % | 0.6 % | 0.0 % | 0.17/0.78 | 83.3 % | 0.7 % | - |  |
| 594 | x-32_y-17 | outer | 1.581 | 0.71 | 0,-4 | 94.9 % | 30.5 % | 0.0 % | 0.1 % | 0.0 % | 0.24/0.69 | 94.0 % | 0.1 % | roads | [crop](photo-audit/x-32_y-17.jpg) |
| 595 | x22_y-7 | outer | 1.581 | 0.52 | 0,0 | 93.3 % | 27.6 % | 0.0 % | 0.0 % | 0.0 % | 0.25/0.49 | 89.8 % | 0.1 % | roads | [crop](photo-audit/x22_y-7.jpg) |
| 596 | x-64_y-13 | outer | 1.581 | 0.44 | 4,0 | 98.5 % | 15.7 % | 0.0 % | 1.4 % | 0.0 % | 0.54/0.63 | 98.6 % | 0.3 % | classes | [crop](photo-audit/x-64_y-13.jpg) |
| 597 | x23_y-17 | outer | 1.580 | 0.73 | 4,4 | 100.0 % | 9.2 % | 0.0 % | 0.5 % | 0.0 % | 0.50/0.83 | 100.0 % | 0.5 % | classes | [crop](photo-audit/x23_y-17.jpg) |
| 598 | x-34_y-11 | outer | 1.579 | 0.72 | 4,4 | 94.1 % | 29.5 % | 0.0 % | 0.3 % | 0.0 % | 0.20/0.57 | 92.5 % | 1.4 % | roads | [crop](photo-audit/x-34_y-11.jpg) |
| 599 | x5_y-8 | inner-ring | 1.579 | 0.50 | 0,4 | 98.1 % | 26.8 % | 0.0 % | 6.1 % | 0.0 % | 0.54/0.92 | 96.2 % | 8.8 % | - |  |
| 600 | x-49_y-13 | outer | 1.579 | 0.44 | 8,4 | 100.0 % | 9.7 % | 0.0 % | 3.2 % | 0.0 % | - | 100.0 % | 0.0 % | classes | [crop](photo-audit/x-49_y-13.jpg) |
| 601 | x17_y-11 | outer | 1.577 | 0.68 | 4,4 | 98.4 % | 25.0 % | 0.0 % | 0.0 % | 0.0 % | 0.03/0.56 | 97.0 % | 0.0 % | roads | [crop](photo-audit/x17_y-11.jpg) |
| 602 | x-51_y-1 | south-strip | 1.576 | 0.74 | 4,4 | 94.6 % | 26.9 % | 0.0 % | 3.7 % | 0.0 % | 0.69/0.89 | 93.0 % | 1.4 % | - |  |
| 603 | x20_y-16 | outer | 1.575 | 0.68 | 4,4 | 95.1 % | 24.7 % | 0.0 % | 11.0 % | 0.0 % | - | 92.8 % | 13.5 % | - |  |
| 604 | x-18_y1 | inner-ring | 1.575 | 0.76 | 4,8 | 89.1 % | 30.6 % | 0.0 % | 5.6 % | 0.0 % | 0.50/0.89 | 94.0 % | 40.7 % | - |  |
| 605 | x36_y-7 | outer | 1.575 | 0.73 | 4,4 | 93.3 % | 27.2 % | 0.0 % | 0.3 % | 0.0 % | 0.61/0.83 | 90.1 % | 0.2 % | - |  |
| 606 | x10_y-13 | outer | 1.573 | 0.76 | 4,4 | 96.7 % | 30.6 % | 0.0 % | 2.5 % | 0.0 % | 0.03/0.45 | 94.6 % | 0.8 % | roads | [crop](photo-audit/x10_y-13.jpg) |
| 607 | x-25_y-11 | outer | 1.573 | 0.32 | 0,-8 | 95.7 % | 43.2 % | 0.0 % | 0.8 % | 0.0 % | - | 95.2 % | 0.0 % | - |  |
| 608 | x24_y-17 | outer | 1.572 | 0.72 | 4,4 | 99.7 % | 12.6 % | 0.0 % | 0.8 % | 0.0 % | 0.47/0.82 | 99.4 % | 0.7 % | classes | [crop](photo-audit/x24_y-17.jpg) |
| 609 | x-35_y-12 | outer | 1.571 | 0.37 | 0,-4 | 99.7 % | 20.7 % | 0.0 % | 0.3 % | 0.0 % | 0.10/0.00 | 99.7 % | 0.0 % | - |  |
| 610 | x26_y-11 | outer | 1.571 | 0.83 | 0,-4 | 87.7 % | 29.8 % | 0.0 % | 0.1 % | 0.0 % | - | 88.0 % | 0.0 % | - |  |
| 611 | x40_y-6 | outer | 1.570 | 0.77 | 4,4 | 93.1 % | 26.4 % | 0.0 % | 3.7 % | 0.0 % | - | 86.6 % | 2.4 % | roofs_no_road | [crop](photo-audit/x40_y-6.jpg) |
| 612 | x37_y-7 | outer | 1.570 | 0.67 | 4,8 | 97.8 % | 20.3 % | 0.0 % | 1.9 % | 0.0 % | 0.53/0.85 | 97.0 % | 0.5 % | - |  |
| 613 | x21_y-12 | outer | 1.568 | 0.60 | 4,4 | 92.0 % | 21.8 % | 0.0 % | 2.9 % | 0.0 % | - | 92.8 % | 0.9 % | - |  |
| 614 | x13_y-16 | outer | 1.568 | 0.63 | 4,4 | 99.9 % | 25.7 % | 0.0 % | 6.8 % | 0.0 % | 0.21/0.67 | 97.6 % | 12.6 % | roads | [crop](photo-audit/x13_y-16.jpg) |
| 615 | x20_y-17 | outer | 1.568 | 0.70 | 4,4 | 98.8 % | 19.0 % | 0.0 % | 4.1 % | 0.0 % | 0.49/0.80 | 97.9 % | 4.9 % | classes | [crop](photo-audit/x20_y-17.jpg) |
| 616 | x-56_y-5 | outer | 1.567 | 0.81 | 4,4 | 99.6 % | 23.0 % | 0.0 % | 1.3 % | 0.0 % | 0.34/0.90 | 99.9 % | 3.2 % | roads | [crop](photo-audit/x-56_y-5.jpg) |
| 617 | x41_y-6 | outer | 1.566 | 0.73 | 0,0 | 94.8 % | 21.5 % | 0.0 % | 3.4 % | 0.0 % | 0.86/0.77 | 88.7 % | 1.0 % | - |  |
| 618 | x-57_y-4 | river-forest | 1.565 | 0.75 | 4,8 | 99.2 % | 21.2 % | 0.0 % | 0.9 % | 0.0 % | 0.38/0.90 | 99.4 % | 4.3 % | - |  |
| 619 | x-64_y-5 | outer | 1.565 | 0.48 | 4,4 | 96.9 % | 10.0 % | 0.0 % | 1.8 % | 0.0 % | 0.04/0.90 | 96.5 % | 0.0 % | classes | [crop](photo-audit/x-64_y-5.jpg) |
| 620 | x-21_y-10 | outer | 1.564 | 0.63 | 0,-4 | 92.5 % | 24.2 % | 0.0 % | 3.6 % | 0.0 % | - | 89.8 % | 3.4 % | roofs_no_road | [crop](photo-audit/x-21_y-10.jpg) |
| 621 | x-57_y-6 | outer | 1.564 | 0.68 | 4,0 | 95.8 % | 8.2 % | 0.0 % | 0.8 % | 0.0 % | 0.03/0.93 | 95.3 % | 0.0 % | classes | [crop](photo-audit/x-57_y-6.jpg) |
| 622 | x-36_y-14 | outer | 1.564 | 0.30 | 8,4 | 98.2 % | 38.4 % | 0.0 % | 0.0 % | 0.0 % | - | 98.2 % | 0.0 % | - |  |
| 623 | x21_y-5 | river-forest | 1.564 | 0.75 | 0,0 | 87.5 % | 33.1 % | 0.0 % | 0.0 % | 0.0 % | - | 85.5 % | 0.0 % | - |  |
| 624 | x-6_y-10 | outer | 1.563 | 0.62 | 0,-4 | 93.4 % | 18.5 % | 0.0 % | 0.1 % | 0.0 % | - | 88.4 % | 0.5 % | classes | [crop](photo-audit/x-6_y-10.jpg) |
| 625 | x6_y-13 | outer | 1.563 | 0.73 | 0,-4 | 88.3 % | 36.5 % | 0.0 % | 0.4 % | 0.0 % | - | 80.9 % | 0.9 % | - |  |
| 626 | x38_y-13 | outer | 1.563 | 0.36 | 4,0 | 99.9 % | 26.3 % | 0.0 % | 2.0 % | 0.0 % | - | 99.7 % | 0.0 % | - |  |
| 627 | x29_y-4 | outer | 1.562 | 0.61 | 4,4 | 91.1 % | 33.9 % | 0.3 % | 0.0 % | 0.0 % | 0.57/0.78 | 89.2 % | 0.0 % | - |  |
| 628 | x4_y-10 | outer | 1.561 | 0.44 | 0,0 | 94.4 % | 30.3 % | 0.0 % | 4.2 % | 0.0 % | 0.54/0.78 | 93.5 % | 25.8 % | - |  |
| 629 | x5_y-14 | river-forest | 1.560 | 0.39 | 8,4 | 94.3 % | 34.1 % | 0.1 % | 2.2 % | 0.0 % | - | 93.8 % | 7.5 % | - |  |
| 630 | x39_y-6 | outer | 1.559 | 0.78 | 4,4 | 92.3 % | 25.3 % | 0.0 % | 0.9 % | 0.0 % | - | 85.6 % | 0.7 % | - |  |
| 631 | x-45_y-5 | river-forest | 1.558 | 0.54 | 4,4 | 94.3 % | 30.7 % | 0.0 % | 3.1 % | 0.0 % | 0.66/0.85 | 89.2 % | 2.3 % | - |  |
| 632 | x-60_y2 | south-strip | 1.558 | 0.71 | 4,4 | 95.8 % | 22.7 % | 0.0 % | 2.8 % | 0.0 % | 0.40/0.75 | 97.1 % | 11.4 % | - |  |
| 633 | x-4_y-13 | outer | 1.558 | 0.45 | 4,8 | 98.3 % | 28.6 % | 0.0 % | 1.1 % | 0.0 % | 0.04/0.42 | 98.0 % | 3.1 % | roads | [crop](photo-audit/x-4_y-13.jpg) |
| 634 | x-43_y-1 | south-strip | 1.557 | 0.71 | 4,4 | 97.6 % | 26.0 % | 0.0 % | 0.8 % | 0.0 % | 0.33/0.80 | 95.4 % | 5.3 % | roads | [crop](photo-audit/x-43_y-1.jpg) |
| 635 | x-51_y-2 | south-strip | 1.557 | 0.64 | -4,-8 | 98.7 % | 28.3 % | 0.0 % | 2.5 % | 0.0 % | 0.31/0.84 | 98.8 % | 2.6 % | roads | [crop](photo-audit/x-51_y-2.jpg) |
| 636 | x41_y-9 | outer | 1.557 | 0.67 | 4,0 | 98.0 % | 20.8 % | 0.0 % | 0.8 % | 0.0 % | 0.45/0.82 | 97.8 % | 0.2 % | - |  |
| 637 | x39_y-16 | outer | 1.556 | 0.89 | 4,4 | 96.4 % | 14.2 % | 0.0 % | 3.7 % | 0.0 % | - | 94.8 % | 0.0 % | classes | [crop](photo-audit/x39_y-16.jpg) |
| 638 | x26_y-14 | outer | 1.556 | 0.77 | 4,4 | 91.0 % | 22.7 % | 0.0 % | 0.5 % | 0.0 % | - | 90.7 % | 0.1 % | - |  |
| 639 | x36_y-2 | river-forest | 1.555 | 0.75 | 4,4 | 91.0 % | 40.7 % | 0.0 % | 0.3 % | 0.0 % | 0.73/0.90 | 80.3 % | 0.2 % | - |  |
| 640 | x-60_y-8 | outer | 1.554 | 0.60 | 8,4 | 99.4 % | 9.2 % | 0.0 % | 1.1 % | 0.0 % | 0.33/0.54 | 99.5 % | 0.1 % | classes, roads | [crop](photo-audit/x-60_y-8.jpg) |
| 641 | x28_y-8 | outer | 1.554 | 0.40 | 4,-8 | 96.0 % | 36.6 % | 0.0 % | 2.8 % | 0.0 % | - | 91.6 % | 0.0 % | - |  |
| 642 | x-62_y-12 | outer | 1.554 | 0.55 | 0,-8 | 96.4 % | 10.1 % | 0.0 % | 1.8 % | 0.0 % | - | 95.3 % | 0.0 % | classes | [crop](photo-audit/x-62_y-12.jpg) |
| 643 | x-38_y-9 | outer | 1.552 | 0.46 | 0,-8 | 87.3 % | 38.8 % | 0.0 % | 0.3 % | 0.0 % | 0.52/0.62 | 88.8 % | 0.6 % | - |  |
| 644 | x-51_y-4 | river-forest | 1.552 | 0.55 | 8,4 | 89.0 % | 29.3 % | 0.0 % | 0.3 % | 0.0 % | - | 87.9 % | 0.2 % | - |  |
| 645 | x20_y-10 | outer | 1.552 | 0.29 | 4,-4 | 98.6 % | 42.4 % | 0.4 % | 0.0 % | 0.0 % | - | 98.7 % | 0.0 % | - |  |
| 646 | x25_y-6 | outer | 1.552 | 0.32 | 8,4 | 98.4 % | 36.7 % | 0.0 % | 0.0 % | 0.0 % | - | 96.9 % | 0.0 % | - |  |
| 647 | x19_y-5 | river-forest | 1.550 | 0.76 | 4,4 | 95.6 % | 28.0 % | 0.0 % | 0.1 % | 0.0 % | 0.52/0.85 | 92.4 % | 0.2 % | - |  |
| 648 | x4_y-14 | river-forest | 1.550 | 0.40 | 4,8 | 94.2 % | 32.8 % | 0.1 % | 0.9 % | 0.0 % | - | 89.9 % | 11.6 % | - |  |
| 649 | x-51_y-16 | outer | 1.550 | 0.53 | 4,4 | 99.9 % | 10.8 % | 0.0 % | 7.8 % | 0.0 % | - | 100.0 % | 0.0 % | classes | [crop](photo-audit/x-51_y-16.jpg) |
| 650 | x36_y-6 | outer | 1.548 | 0.74 | 4,4 | 96.1 % | 21.7 % | 0.0 % | 1.3 % | 0.0 % | 0.50/0.73 | 94.2 % | 2.3 % | - |  |
| 651 | x21_y-7 | outer | 1.548 | 0.47 | 4,4 | 94.8 % | 31.1 % | 0.0 % | 0.1 % | 0.0 % | 0.15/0.36 | 92.2 % | 0.0 % | roads | [crop](photo-audit/x21_y-7.jpg) |
| 652 | x-59_y-17 | outer | 1.547 | 0.45 | 4,0 | 100.0 % | 12.6 % | 0.0 % | 3.8 % | 0.0 % | - | 100.0 % | 0.0 % | classes | [crop](photo-audit/x-59_y-17.jpg) |
| 653 | x27_y-13 | outer | 1.546 | 0.76 | 4,4 | 91.4 % | 22.9 % | 0.0 % | 0.8 % | 0.0 % | - | 91.2 % | 0.0 % | - |  |
| 654 | x4_y1 | centro | 1.546 | 0.60 | 4,4 | 89.7 % | 42.5 % | 0.0 % | 6.1 % | 0.0 % | 0.72/0.82 | 87.7 % | 5.4 % | - |  |
| 655 | x37_y-10 | outer | 1.545 | 0.73 | 4,4 | 98.1 % | 19.5 % | 0.0 % | 0.3 % | 0.0 % | 0.42/0.75 | 96.9 % | 0.1 % | classes | [crop](photo-audit/x37_y-10.jpg) |
| 656 | x39_y-9 | outer | 1.544 | 0.77 | 4,4 | 97.9 % | 16.0 % | 0.0 % | 0.8 % | 0.0 % | 0.35/0.54 | 95.0 % | 0.0 % | classes | [crop](photo-audit/x39_y-9.jpg) |
| 657 | x-47_y1 | south-strip | 1.544 | 0.67 | 8,4 | 93.3 % | 35.1 % | 0.0 % | 0.3 % | 0.0 % | 0.40/0.76 | 91.9 % | 0.4 % | - |  |
| 658 | x-36_y-11 | outer | 1.543 | 0.36 | 8,4 | 97.4 % | 33.2 % | 0.0 % | 0.1 % | 0.0 % | - | 95.4 % | 0.3 % | - |  |
| 659 | x38_y-16 | outer | 1.543 | 0.52 | 0,0 | 95.2 % | 19.6 % | 0.0 % | 4.1 % | 0.0 % | - | 93.8 % | 0.1 % | classes |  |
| 660 | x-54_y-7 | outer | 1.543 | 0.83 | 4,4 | 99.5 % | 24.2 % | 0.0 % | 0.8 % | 0.0 % | 0.32/0.88 | 98.8 % | 6.6 % | roads |  |
| 661 | x-37_y-2 | inner-ring | 1.543 | 0.74 | 4,4 | 93.1 % | 32.1 % | 0.0 % | 2.7 % | 0.0 % | 0.53/0.65 | 84.2 % | 8.6 % | - |  |
| 662 | x-58_y-5 | outer | 1.543 | 0.77 | 4,4 | 99.9 % | 23.1 % | 0.0 % | 1.3 % | 0.0 % | 0.39/0.90 | 99.9 % | 2.5 % | - |  |
| 663 | x-51_y-12 | outer | 1.542 | 0.51 | 8,4 | 100.0 % | 9.8 % | 0.0 % | 7.0 % | 0.0 % | - | 100.0 % | 0.0 % | classes |  |
| 664 | x36_y-9 | outer | 1.542 | 0.76 | 4,4 | 98.9 % | 22.8 % | 0.0 % | 0.5 % | 0.0 % | 0.35/0.79 | 97.3 % | 1.5 % | - |  |
| 665 | x-9_y-15 | outer | 1.541 | 0.62 | 4,4 | 93.8 % | 32.4 % | 0.0 % | 0.3 % | 0.0 % | 0.28/0.57 | 90.2 % | 1.7 % | roads |  |
| 666 | x32_y-17 | outer | 1.540 | 0.39 | 12,4 | 100.0 % | 21.8 % | 0.0 % | 2.3 % | 0.0 % | - | 100.0 % | 0.0 % | - |  |
| 667 | x-27_y-10 | outer | 1.540 | 0.34 | 0,-4 | 95.7 % | 41.5 % | 0.0 % | 0.6 % | 0.0 % | - | 96.2 % | 0.0 % | - |  |
| 668 | x-7_y-3 | sonhos-boca | 1.539 | 0.82 | 0,-4 | 94.4 % | 17.9 % | 0.0 % | 0.4 % | 0.0 % | 0.83/0.85 | 90.1 % | 0.1 % | classes |  |
| 669 | x15_y-13 | outer | 1.539 | 0.52 | 8,8 | 98.8 % | 27.7 % | 0.0 % | 8.9 % | 0.0 % | 0.34/0.71 | 98.7 % | 18.0 % | roads |  |
| 670 | x-5_y-11 | outer | 1.538 | 0.41 | 4,0 | 95.7 % | 28.6 % | 0.0 % | 0.0 % | 0.0 % | - | 93.8 % | 0.0 % | - |  |
| 671 | x-25_y-12 | outer | 1.536 | 0.45 | -4,-4 | 98.8 % | 38.8 % | 0.0 % | 0.3 % | 0.0 % | 0.06/0.61 | 98.6 % | 0.1 % | roads |  |
| 672 | x-4_y-16 | outer | 1.535 | 0.68 | 4,8 | 95.8 % | 27.2 % | 0.0 % | 2.9 % | 0.0 % | 0.42/0.66 | 92.4 % | 6.4 % | - |  |
| 673 | x16_y-8 | outer | 1.534 | 0.39 | 0,-4 | 95.0 % | 34.4 % | 0.0 % | 0.5 % | 0.0 % | - | 95.0 % | 0.0 % | - |  |
| 674 | x-45_y-16 | outer | 1.533 | 0.55 | 4,0 | 99.2 % | 13.8 % | 0.0 % | 7.4 % | 0.0 % | - | 99.3 % | 0.0 % | classes |  |
| 675 | x-44_y-5 | river-forest | 1.533 | 0.72 | 4,4 | 96.7 % | 29.4 % | 0.0 % | 1.0 % | 0.0 % | 0.35/0.73 | 93.4 % | 3.4 % | - |  |
| 676 | x-5_y-2 | sonhos-boca | 1.530 | 0.56 | 0,-4 | 94.7 % | 14.4 % | 0.0 % | 0.1 % | 0.0 % | - | 93.5 % | 0.0 % | classes |  |
| 677 | x-21_y-13 | outer | 1.529 | 0.76 | 4,4 | 98.7 % | 23.5 % | 0.0 % | 0.3 % | 0.0 % | 0.28/0.72 | 98.2 % | 1.0 % | roads |  |
| 678 | x-11_y-15 | outer | 1.529 | 0.80 | 4,4 | 97.3 % | 32.2 % | 0.0 % | 0.6 % | 0.0 % | 0.17/0.66 | 94.1 % | 3.8 % | roads |  |
| 679 | x16_y-15 | outer | 1.528 | 0.60 | 4,4 | 99.2 % | 29.4 % | 0.0 % | 13.5 % | 0.0 % | 0.50/0.82 | 99.4 % | 26.7 % | - |  |
| 680 | x41_y-17 | outer | 1.528 | 0.63 | 4,4 | 97.4 % | 25.0 % | 0.0 % | 0.5 % | 0.0 % | 0.09/0.42 | 95.0 % | 0.0 % | roads |  |
| 681 | x-7_y-6 | river-forest | 1.528 | 0.76 | 0,-4 | 91.9 % | 27.3 % | 0.0 % | 0.4 % | 0.0 % | - | 86.9 % | 0.0 % | - |  |
| 682 | x-20_y1 | inner-ring | 1.528 | 0.76 | 0,4 | 88.1 % | 30.8 % | 0.0 % | 4.9 % | 0.0 % | 0.85/0.90 | 87.5 % | 30.2 % | - |  |
| 683 | x37_y-15 | outer | 1.525 | 0.40 | 8,4 | 99.9 % | 24.6 % | 0.0 % | 3.3 % | 0.0 % | - | 99.3 % | 0.0 % | - |  |
| 684 | x-53_y-5 | river-forest | 1.525 | 0.66 | 4,4 | 96.4 % | 29.9 % | 0.0 % | 0.5 % | 0.0 % | 0.38/0.76 | 93.2 % | 3.0 % | - |  |
| 685 | x-57_y-15 | outer | 1.525 | 0.52 | 0,-4 | 98.1 % | 18.4 % | 0.0 % | 7.6 % | 0.0 % | - | 98.2 % | 0.0 % | classes |  |
| 686 | x-35_y-10 | outer | 1.525 | 0.45 | 4,0 | 94.2 % | 36.5 % | 0.0 % | 1.9 % | 0.0 % | 0.51/0.64 | 93.7 % | 0.8 % | - |  |
| 687 | x-5_y-3 | sonhos-boca | 1.524 | 0.69 | 0,4 | 95.5 % | 18.5 % | 0.0 % | 0.0 % | 0.0 % | 0.66/0.84 | 95.9 % | 1.7 % | classes |  |
| 688 | x-9_y-8 | outer | 1.524 | 0.62 | 8,4 | 92.1 % | 34.1 % | 0.0 % | 0.6 % | 0.0 % | 0.79/0.89 | 84.7 % | 1.8 % | - |  |
| 689 | x25_y-15 | outer | 1.524 | 0.70 | 4,4 | 91.1 % | 23.9 % | 0.0 % | 0.0 % | 0.0 % | - | 91.5 % | 0.0 % | - |  |
| 690 | x-41_y2 | inner-ring | 1.523 | 0.65 | 4,8 | 93.8 % | 32.6 % | 0.1 % | 6.4 % | 0.0 % | 0.69/0.88 | 93.1 % | 13.8 % | - |  |
| 691 | x31_y-17 | outer | 1.523 | 0.39 | 0,-4 | 99.4 % | 25.5 % | 0.0 % | 1.8 % | 0.0 % | - | 99.6 % | 0.0 % | - |  |
| 692 | x35_y-7 | outer | 1.523 | 0.52 | 0,-8 | 92.6 % | 24.1 % | 0.0 % | 2.0 % | 0.0 % | - | 92.5 % | 0.0 % | - |  |
| 693 | x-2_y-15 | outer | 1.522 | 0.80 | 0,-4 | 91.1 % | 34.7 % | 0.0 % | 0.3 % | 0.0 % | 0.24/0.40 | 81.2 % | 0.5 % | - |  |
| 694 | x33_y-12 | outer | 1.522 | 0.72 | 4,4 | 97.3 % | 25.0 % | 0.0 % | 0.0 % | 0.0 % | 0.37/0.71 | 94.7 % | 0.7 % | - |  |
| 695 | x23_y-10 | outer | 1.521 | 0.37 | 4,0 | 98.2 % | 31.8 % | 0.0 % | 1.7 % | 0.0 % | - | 98.6 % | 0.0 % | - |  |
| 696 | x-46_y-17 | outer | 1.520 | 0.65 | 8,4 | 100.0 % | 11.0 % | 0.0 % | 6.5 % | 0.0 % | - | 100.0 % | 0.0 % | classes |  |
| 697 | x17_y-3 | inner-ring | 1.520 | 0.64 | 0,0 | 87.8 % | 35.2 % | 0.0 % | 0.0 % | 0.0 % | 0.00/0.00 | 87.2 % | 0.0 % | - |  |
| 698 | x-46_y-14 | outer | 1.520 | 0.46 | 4,4 | 97.4 % | 37.1 % | 0.1 % | 0.6 % | 0.0 % | 0.11/0.53 | 95.9 % | 0.8 % | roads |  |
| 699 | x4_y-3 | inner-ring | 1.519 | 0.88 | 4,4 | 94.7 % | 27.7 % | 0.0 % | 0.3 % | 0.0 % | 0.79/0.92 | 87.9 % | 0.6 % | - |  |
| 700 | x-32_y-16 | outer | 1.519 | 0.45 | 8,4 | 95.2 % | 35.0 % | 0.0 % | 1.4 % | 0.0 % | 0.47/0.65 | 94.8 % | 0.7 % | - |  |
| 701 | x-39_y2 | inner-ring | 1.519 | 0.64 | 0,4 | 87.0 % | 28.7 % | 0.0 % | 9.7 % | 0.0 % | 0.80/0.93 | 90.6 % | 61.6 % | - |  |
| 702 | x-4_y-11 | outer | 1.519 | 0.38 | 0,-8 | 98.3 % | 28.0 % | 0.0 % | 0.4 % | 0.0 % | - | 98.1 % | 0.0 % | - |  |
| 703 | x-54_y-13 | outer | 1.518 | 0.62 | 4,0 | 97.7 % | 12.7 % | 0.0 % | 3.6 % | 0.0 % | - | 97.2 % | 0.0 % | classes |  |
| 704 | x27_y-15 | outer | 1.518 | 0.51 | 0,4 | 97.0 % | 19.8 % | 0.0 % | 3.3 % | 0.0 % | 0.34/0.46 | 96.8 % | 1.0 % | classes |  |
| 705 | x-37_y-11 | outer | 1.517 | 0.49 | 0,-4 | 90.0 % | 34.2 % | 0.0 % | 1.0 % | 0.0 % | - | 87.7 % | 0.0 % | - |  |
| 706 | x-20_y-9 | outer | 1.517 | 0.51 | 4,0 | 92.6 % | 30.2 % | 0.0 % | 2.7 % | 0.0 % | - | 87.9 % | 0.7 % | - |  |
| 707 | x-5_y-7 | outer | 1.517 | 0.38 | 16,4 | 99.9 % | 23.9 % | 0.0 % | 0.4 % | 0.0 % | - | 100.0 % | 0.0 % | - |  |
| 708 | x26_y-12 | outer | 1.513 | 0.73 | 4,4 | 95.9 % | 21.2 % | 0.0 % | 1.0 % | 0.0 % | - | 86.0 % | 3.4 % | - |  |
| 709 | x-50_y-1 | south-strip | 1.513 | 0.75 | 4,4 | 95.7 % | 28.1 % | 0.0 % | 1.9 % | 0.0 % | 0.69/0.87 | 90.8 % | 2.6 % | - |  |
| 710 | x11_y-14 | outer | 1.513 | 0.56 | 4,4 | 93.0 % | 22.8 % | 0.0 % | 1.5 % | 0.0 % | 0.35/0.71 | 92.2 % | 1.6 % | - |  |
| 711 | x24_y-4 | outer | 1.512 | 0.77 | 4,4 | 91.6 % | 34.6 % | 0.0 % | 0.0 % | 0.0 % | 0.00/0.20 | 90.7 % | 0.0 % | - |  |
| 712 | x6_y-8 | river-forest | 1.512 | 0.73 | 0,4 | 95.6 % | 26.4 % | 0.0 % | 1.1 % | 0.0 % | 0.65/0.93 | 93.9 % | 7.5 % | - |  |
| 713 | x8_y-13 | outer | 1.512 | 0.63 | 8,8 | 91.3 % | 29.3 % | 0.0 % | 1.8 % | 0.0 % | - | 90.4 % | 0.1 % | - |  |
| 714 | x-50_y-17 | outer | 1.512 | 0.57 | 8,4 | 100.0 % | 10.3 % | 0.0 % | 5.7 % | 0.0 % | - | 100.0 % | 0.0 % | classes |  |
| 715 | x-59_y-3 | south-strip | 1.511 | 0.77 | 4,4 | 96.8 % | 28.5 % | 0.0 % | 0.5 % | 0.0 % | 0.52/0.92 | 95.8 % | 4.0 % | - |  |
| 716 | x28_y-3 | river-forest | 1.510 | 0.68 | 4,8 | 94.1 % | 42.2 % | 0.0 % | 0.3 % | 0.0 % | 0.45/0.81 | 86.1 % | 2.6 % | - |  |
| 717 | x0_y-14 | river-forest | 1.510 | 0.70 | 4,4 | 94.2 % | 31.8 % | 0.0 % | 0.1 % | 0.0 % | 0.40/0.56 | 86.4 % | 1.6 % | - |  |
| 718 | x-56_y-4 | river-forest | 1.509 | 0.73 | 4,4 | 99.3 % | 26.3 % | 0.0 % | 1.8 % | 0.0 % | 0.45/0.92 | 99.6 % | 3.7 % | - |  |
| 719 | x-30_y-13 | outer | 1.508 | 0.34 | 0,0 | 99.4 % | 43.3 % | 0.0 % | 0.0 % | 0.0 % | 0.36/0.56 | 99.4 % | 0.2 % | - |  |
| 720 | x10_y-11 | outer | 1.508 | 0.53 | 4,4 | 93.3 % | 20.7 % | 0.0 % | 1.1 % | 0.0 % | - | 94.1 % | 0.3 % | - |  |
| 721 | x-24_y-15 | outer | 1.507 | 0.30 | 4,0 | 99.9 % | 39.5 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | 0.0 % | - |  |
| 722 | x-64_y-16 | outer | 1.506 | 0.67 | 4,4 | 99.2 % | 5.4 % | 0.0 % | 1.8 % | 0.0 % | - | 99.2 % | 0.0 % | classes |  |
| 723 | x37_y-13 | outer | 1.506 | 0.42 | 8,4 | 99.0 % | 27.1 % | 0.0 % | 3.8 % | 0.0 % | - | 98.8 % | 0.0 % | - |  |
| 724 | x-6_y-17 | outer | 1.504 | 0.42 | 4,4 | 98.4 % | 33.7 % | 0.0 % | 0.9 % | 0.0 % | 0.13/0.36 | 97.5 % | 1.8 % | roads |  |
| 725 | x-49_y-1 | south-strip | 1.504 | 0.69 | 4,4 | 97.3 % | 29.1 % | 0.0 % | 1.5 % | 0.0 % | 0.52/0.83 | 92.6 % | 3.4 % | - |  |
| 726 | x34_y-15 | outer | 1.504 | 0.42 | 8,0 | 99.4 % | 22.4 % | 0.0 % | 1.8 % | 0.0 % | - | 98.6 % | 0.0 % | - |  |
| 727 | x32_y0 | inner-ring | 1.504 | 0.80 | 4,4 | 93.2 % | 44.7 % | 0.0 % | 0.3 % | 0.0 % | 0.60/0.79 | 75.7 % | 6.4 % | - |  |
| 728 | x-14_y-10 | river-forest | 1.503 | 0.72 | 0,-4 | 91.1 % | 28.4 % | 0.0 % | 0.4 % | 0.0 % | - | 89.7 % | 0.4 % | - |  |
| 729 | x38_y-17 | outer | 1.502 | 0.66 | 4,4 | 96.7 % | 22.2 % | 0.0 % | 2.8 % | 0.0 % | 0.40/0.47 | 92.9 % | 0.2 % | - |  |
| 730 | x-24_y-9 | outer | 1.501 | 0.28 | 8,0 | 99.9 % | 43.9 % | 0.0 % | 0.0 % | 0.0 % | - | 99.8 % | 0.0 % | - |  |
| 731 | x41_y-10 | outer | 1.500 | 0.79 | 4,4 | 98.5 % | 21.2 % | 0.0 % | 0.5 % | 0.0 % | 0.53/0.83 | 97.5 % | 0.8 % | - |  |
| 732 | x-53_y-11 | outer | 1.499 | 0.46 | 4,4 | 100.0 % | 11.3 % | 0.0 % | 1.8 % | 0.0 % | - | 100.0 % | 0.0 % | classes |  |
| 733 | x-8_y-9 | outer | 1.499 | 0.76 | 4,4 | 92.4 % | 32.9 % | 0.0 % | 0.5 % | 0.0 % | 0.65/0.80 | 87.6 % | 6.0 % | - |  |
| 734 | x-33_y-16 | outer | 1.498 | 0.44 | 4,4 | 98.8 % | 33.6 % | 0.1 % | 1.8 % | 0.0 % | 0.40/0.67 | 98.6 % | 0.3 % | - |  |
| 735 | x38_y-9 | outer | 1.498 | 0.65 | 4,4 | 99.0 % | 19.7 % | 0.0 % | 1.0 % | 0.0 % | 0.53/0.80 | 97.7 % | 0.5 % | classes |  |
| 736 | x-7_y-15 | outer | 1.498 | 0.77 | 4,4 | 98.5 % | 27.9 % | 0.0 % | 0.9 % | 0.0 % | 0.19/0.60 | 97.4 % | 0.7 % | roads |  |
| 737 | x38_y-7 | outer | 1.498 | 0.79 | 4,4 | 94.0 % | 22.0 % | 0.0 % | 1.5 % | 0.0 % | - | 93.2 % | 0.2 % | - |  |
| 738 | x7_y-13 | outer | 1.498 | 0.75 | 0,-4 | 92.1 % | 33.0 % | 0.0 % | 0.1 % | 0.0 % | - | 83.3 % | 0.0 % | - |  |
| 739 | x38_y-10 | outer | 1.497 | 0.61 | 4,4 | 99.4 % | 17.8 % | 0.0 % | 1.7 % | 0.0 % | 0.61/0.86 | 99.2 % | 0.2 % | classes |  |
| 740 | x12_y-15 | outer | 1.497 | 0.80 | 4,4 | 95.9 % | 19.8 % | 0.0 % | 2.8 % | 0.0 % | - | 91.9 % | 4.9 % | classes |  |
| 741 | x6_y-17 | river-forest | 1.497 | 0.63 | 8,4 | 92.0 % | 34.6 % | 0.0 % | 5.6 % | 0.0 % | - | 92.6 % | 0.7 % | - |  |
| 742 | x39_y-11 | outer | 1.496 | 0.61 | 8,4 | 98.1 % | 14.1 % | 0.0 % | 2.8 % | 0.0 % | - | 95.7 % | 0.0 % | classes |  |
| 743 | x26_y-13 | outer | 1.496 | 0.83 | 0,-4 | 90.9 % | 23.9 % | 0.0 % | 0.1 % | 0.0 % | - | 94.9 % | 0.1 % | - |  |
| 744 | x3_y-10 | outer | 1.496 | 0.60 | 4,8 | 93.3 % | 29.3 % | 0.0 % | 3.7 % | 0.0 % | 0.79/0.79 | 91.6 % | 1.3 % | - |  |
| 745 | x-44_y-4 | south-strip | 1.496 | 0.81 | 0,0 | 99.0 % | 25.5 % | 0.0 % | 0.6 % | 0.0 % | 0.32/0.75 | 99.1 % | 2.0 % | roads |  |
| 746 | x-34_y-17 | outer | 1.495 | 0.45 | 4,8 | 99.0 % | 31.8 % | 0.1 % | 1.7 % | 0.0 % | 0.32/0.60 | 98.7 % | 0.3 % | roads |  |
| 747 | x-5_y-15 | outer | 1.495 | 0.61 | 4,4 | 94.7 % | 35.3 % | 0.0 % | 2.2 % | 0.0 % | 0.33/0.56 | 91.0 % | 1.4 % | roads |  |
| 748 | x-57_y-7 | outer | 1.495 | 0.63 | 4,4 | 100.0 % | 14.8 % | 0.0 % | 1.8 % | 0.0 % | 0.54/0.77 | 99.6 % | 1.9 % | classes |  |
| 749 | x31_y-11 | outer | 1.495 | 0.78 | 0,-4 | 92.4 % | 24.7 % | 0.0 % | 0.0 % | 0.0 % | - | 91.0 % | 0.0 % | - |  |
| 750 | x-23_y-15 | outer | 1.495 | 0.32 | 4,0 | 99.2 % | 39.0 % | 0.0 % | 0.1 % | 0.0 % | - | 99.4 % | 0.0 % | - |  |
| 751 | x-50_y-14 | outer | 1.494 | 0.52 | 0,0 | 99.9 % | 12.1 % | 0.0 % | 5.6 % | 0.0 % | - | 99.9 % | 0.0 % | classes |  |
| 752 | x25_y-11 | outer | 1.494 | 0.79 | 0,4 | 92.6 % | 22.5 % | 0.0 % | 0.0 % | 0.0 % | - | 92.9 % | 0.0 % | - |  |
| 753 | x-2_y-13 | outer | 1.493 | 0.45 | 8,8 | 94.5 % | 29.9 % | 0.0 % | 1.3 % | 0.0 % | 0.57/0.53 | 93.9 % | 0.6 % | - |  |
| 754 | x-40_y-11 | outer | 1.492 | 0.34 | 4,0 | 99.4 % | 35.0 % | 0.1 % | 0.1 % | 0.0 % | - | 98.8 % | 0.0 % | - |  |
| 755 | x14_y-13 | outer | 1.492 | 0.73 | 4,4 | 99.7 % | 28.4 % | 0.0 % | 6.0 % | 0.0 % | 0.34/0.78 | 98.4 % | 17.0 % | roads |  |
| 756 | x-18_y-2 | inner-ring | 1.490 | 0.78 | 4,4 | 93.5 % | 24.9 % | 0.0 % | 1.0 % | 0.0 % | 0.76/0.77 | 91.2 % | 0.9 % | - |  |
| 757 | x-8_y-4 | sonhos-boca | 1.489 | 0.69 | 0,4 | 92.4 % | 33.2 % | 0.0 % | 1.0 % | 0.0 % | 0.74/0.84 | 84.5 % | 11.2 % | - |  |
| 758 | x-4_y1 | sonhos-boca | 1.489 | 0.83 | 4,4 | 36.5 % | 47.4 % | 0.0 % | 1.0 % | 0.0 % | 0.61/0.81 | 10.4 % | 0.6 % | - |  |
| 759 | x0_y-17 | outer | 1.489 | 0.80 | 0,-4 | 92.9 % | 31.2 % | 0.0 % | 0.0 % | 0.0 % | - | 84.1 % | 0.0 % | - |  |
| 760 | x36_y-5 | outer | 1.488 | 0.69 | 4,4 | 98.2 % | 20.4 % | 0.0 % | 2.3 % | 0.0 % | 0.62/0.78 | 96.7 % | 0.6 % | - |  |
| 761 | x-46_y-5 | river-forest | 1.488 | 0.81 | 0,0 | 96.8 % | 25.4 % | 0.0 % | 1.0 % | 0.0 % | 0.51/0.77 | 95.2 % | 4.3 % | - |  |
| 762 | x19_y-17 | outer | 1.487 | 0.75 | 4,4 | 99.9 % | 19.2 % | 0.0 % | 4.5 % | 0.0 % | 0.56/0.78 | 99.9 % | 4.8 % | classes |  |
| 763 | x23_y2 | inner-ring | 1.487 | 0.00 | -20,32 | 0.3 % | 2.7 % | 0.0 % | 66.8 % | 0.0 % | - | 1.3 % | 0.0 % | - |  |
| 764 | x13_y-9 | outer | 1.486 | 0.77 | 8,4 | 97.5 % | 25.1 % | 0.0 % | 1.7 % | 0.0 % | 0.57/0.81 | 96.3 % | 0.6 % | - |  |
| 765 | x10_y-5 | river-forest | 1.486 | 0.76 | 4,4 | 95.0 % | 30.9 % | 0.0 % | 0.0 % | 0.0 % | 0.12/0.41 | 94.4 % | 1.3 % | roads |  |
| 766 | x-30_y-4 | inner-ring | 1.485 | 0.79 | 4,0 | 92.7 % | 35.9 % | 0.0 % | 2.0 % | 0.0 % | 0.73/0.86 | 89.2 % | 3.8 % | - |  |
| 767 | x23_y-5 | outer | 1.484 | 0.61 | 4,4 | 94.4 % | 34.0 % | 0.0 % | 0.0 % | 0.0 % | 0.01/0.31 | 93.6 % | 0.0 % | roads |  |
| 768 | x4_y-11 | outer | 1.484 | 0.47 | 4,4 | 97.0 % | 24.8 % | 0.0 % | 2.0 % | 0.0 % | 0.68/0.86 | 97.0 % | 8.4 % | - |  |
| 769 | x-3_y-5 | river-forest | 1.483 | 0.16 | -16,-4 | 2.3 % | 46.9 % | 0.0 % | 0.6 % | 0.0 % | - | 1.7 % | 0.0 % | - |  |
| 770 | x-5_y-6 | river-forest | 1.483 | 0.73 | 4,4 | 94.2 % | 23.5 % | 0.0 % | 0.0 % | 0.0 % | - | 89.8 % | 0.0 % | - |  |
| 771 | x-7_y-13 | outer | 1.483 | 0.46 | 4,0 | 95.4 % | 32.8 % | 0.0 % | 1.0 % | 0.0 % | 0.32/0.45 | 94.5 % | 1.0 % | - |  |
| 772 | x-44_y-16 | outer | 1.482 | 0.58 | 4,0 | 100.0 % | 11.2 % | 0.0 % | 4.7 % | 0.0 % | - | 100.0 % | 0.0 % | classes |  |
| 773 | x-45_y-10 | outer | 1.480 | 0.72 | 4,4 | 99.3 % | 30.4 % | 0.0 % | 0.0 % | 0.0 % | 0.18/0.71 | 99.5 % | 0.1 % | roads |  |
| 774 | x-59_y-7 | outer | 1.480 | 0.63 | 4,4 | 98.4 % | 9.3 % | 0.0 % | 1.4 % | 0.0 % | - | 98.6 % | 0.1 % | classes |  |
| 775 | x-35_y-17 | outer | 1.480 | 0.45 | 12,8 | 99.2 % | 32.7 % | 0.0 % | 2.3 % | 0.0 % | 0.32/0.58 | 98.1 % | 0.2 % | roads |  |
| 776 | x-19_y-11 | outer | 1.480 | 0.48 | 4,4 | 96.0 % | 22.8 % | 0.0 % | 2.0 % | 0.0 % | - | 94.9 % | 0.4 % | - |  |
| 777 | x-52_y-10 | outer | 1.480 | 0.65 | 4,4 | 98.4 % | 9.5 % | 0.0 % | 1.5 % | 0.0 % | - | 98.8 % | 0.0 % | classes |  |
| 778 | x11_y-10 | outer | 1.479 | 0.69 | 4,4 | 93.4 % | 27.0 % | 0.0 % | 0.4 % | 0.0 % | 0.42/0.39 | 88.3 % | 1.5 % | - |  |
| 779 | x-64_y3 | south-strip | 1.479 | 0.74 | 0,-4 | 98.9 % | 8.4 % | 0.0 % | 1.7 % | 0.0 % | - | 99.1 % | 0.3 % | classes |  |
| 780 | x-52_y-14 | outer | 1.479 | 0.73 | 0,-4 | 99.7 % | 14.2 % | 0.0 % | 5.5 % | 0.0 % | - | 99.5 % | 0.0 % | classes |  |
| 781 | x-51_y-5 | river-forest | 1.477 | 0.79 | 0,-4 | 91.4 % | 29.9 % | 0.0 % | 0.0 % | 0.0 % | - | 89.6 % | 0.0 % | - |  |
| 782 | x6_y-11 | outer | 1.477 | 0.74 | 4,4 | 90.7 % | 37.6 % | 0.0 % | 2.9 % | 0.0 % | 0.80/0.88 | 87.9 % | 10.2 % | - |  |
| 783 | x-57_y-17 | outer | 1.476 | 0.52 | 4,0 | 100.0 % | 10.8 % | 0.0 % | 4.2 % | 0.0 % | - | 100.0 % | 0.0 % | classes |  |
| 784 | x-32_y-10 | outer | 1.476 | 0.33 | 0,-4 | 98.3 % | 42.2 % | 0.0 % | 0.6 % | 0.0 % | - | 98.5 % | 0.0 % | - |  |
| 785 | x-47_y-2 | south-strip | 1.476 | 0.70 | 4,4 | 98.7 % | 29.0 % | 0.0 % | 1.8 % | 0.0 % | 0.50/0.87 | 95.8 % | 4.7 % | - |  |
| 786 | x32_y-5 | outer | 1.476 | 0.68 | 0,-4 | 89.2 % | 36.8 % | 0.0 % | 0.1 % | 0.0 % | - | 87.5 % | 0.0 % | - |  |
| 787 | x-25_y-10 | outer | 1.475 | 0.37 | 4,-4 | 96.0 % | 39.4 % | 0.0 % | 0.3 % | 0.0 % | - | 96.8 % | 0.0 % | - |  |
| 788 | x-61_y-12 | outer | 1.475 | 0.61 | 4,4 | 98.9 % | 9.9 % | 0.0 % | 1.5 % | 0.0 % | 0.38/0.84 | 97.8 % | 0.2 % | classes |  |
| 789 | x-24_y-13 | outer | 1.472 | 0.45 | 4,4 | 99.0 % | 33.9 % | 0.0 % | 1.0 % | 0.0 % | 0.30/0.63 | 98.3 % | 1.2 % | roads |  |
| 790 | x-8_y-16 | outer | 1.472 | 0.74 | 4,4 | 99.1 % | 25.3 % | 0.0 % | 0.8 % | 0.0 % | 0.22/0.57 | 98.1 % | 0.6 % | roads |  |
| 791 | x21_y-4 | river-forest | 1.472 | 0.70 | 0,-4 | 89.3 % | 35.3 % | 0.0 % | 0.0 % | 0.0 % | - | 88.9 % | 0.0 % | - |  |
| 792 | x-41_y-4 | inner-ring | 1.471 | 0.84 | 0,-4 | 95.5 % | 30.8 % | 0.0 % | 0.8 % | 0.0 % | 0.44/0.64 | 90.9 % | 2.9 % | - |  |
| 793 | x-57_y-16 | outer | 1.471 | 0.68 | 0,-4 | 100.0 % | 14.1 % | 0.0 % | 5.6 % | 0.0 % | - | 100.0 % | 0.0 % | classes |  |
| 794 | x-10_y-15 | outer | 1.471 | 0.52 | 8,4 | 97.5 % | 32.7 % | 0.0 % | 1.5 % | 0.0 % | 0.22/0.60 | 95.3 % | 3.5 % | roads |  |
| 795 | x-6_y-2 | sonhos-boca | 1.471 | 0.65 | 0,-4 | 96.5 % | 14.7 % | 0.0 % | 0.0 % | 0.0 % | - | 95.2 % | 0.0 % | classes |  |
| 796 | x-22_y-7 | outer | 1.470 | 0.37 | -4,-4 | 95.8 % | 40.9 % | 0.0 % | 0.0 % | 0.0 % | - | 96.3 % | 0.3 % | - |  |
| 797 | x-54_y-9 | outer | 1.470 | 0.83 | 4,0 | 98.7 % | 9.3 % | 0.0 % | 1.3 % | 0.0 % | - | 98.9 % | 0.0 % | classes |  |
| 798 | x9_y-12 | outer | 1.470 | 0.65 | 0,-4 | 92.2 % | 27.6 % | 0.0 % | 0.1 % | 0.0 % | - | 91.2 % | 0.2 % | - |  |
| 799 | x-40_y2 | inner-ring | 1.469 | 0.67 | 4,8 | 92.8 % | 31.6 % | 0.0 % | 5.7 % | 0.0 % | 0.68/0.88 | 88.8 % | 37.6 % | - |  |
| 800 | x14_y-10 | outer | 1.469 | 0.69 | 8,4 | 97.1 % | 27.1 % | 0.0 % | 0.9 % | 0.0 % | 0.50/0.74 | 94.6 % | 2.0 % | - |  |
| 801 | x8_y-17 | outer | 1.469 | 0.65 | 4,4 | 96.5 % | 29.5 % | 0.0 % | 7.8 % | 0.0 % | - | 92.3 % | 7.8 % | - |  |
| 802 | x-52_y-16 | outer | 1.467 | 0.75 | 4,0 | 100.0 % | 9.9 % | 0.0 % | 3.3 % | 0.0 % | - | 100.0 % | 0.0 % | classes |  |
| 803 | x-17_y-15 | outer | 1.467 | 0.47 | 4,4 | 96.2 % | 26.9 % | 0.0 % | 2.0 % | 0.0 % | 0.69/0.56 | 94.5 % | 0.3 % | - |  |
| 804 | x-4_y-15 | outer | 1.466 | 0.81 | 4,4 | 98.8 % | 29.9 % | 0.0 % | 2.2 % | 0.0 % | 0.28/0.66 | 96.5 % | 5.8 % | roads |  |
| 805 | x-15_y1 | inner-ring | 1.466 | 0.75 | 4,8 | 90.2 % | 38.3 % | 0.0 % | 5.0 % | 0.0 % | 0.78/0.95 | 93.6 % | 19.1 % | - |  |
| 806 | x-21_y-11 | outer | 1.466 | 0.35 | 4,4 | 99.5 % | 35.0 % | 0.0 % | 0.1 % | 0.0 % | - | 99.8 % | 1.0 % | - |  |
| 807 | x28_y-12 | outer | 1.466 | 0.77 | 0,-4 | 93.3 % | 24.3 % | 0.0 % | 0.1 % | 0.0 % | - | 92.8 % | 0.0 % | - |  |
| 808 | x-7_y-17 | outer | 1.466 | 0.63 | 0,0 | 95.4 % | 30.1 % | 0.1 % | 0.9 % | 0.0 % | 0.34/0.53 | 93.1 % | 2.2 % | - |  |
| 809 | x-10_y-17 | outer | 1.465 | 0.53 | 0,-8 | 97.3 % | 30.7 % | 0.0 % | 0.4 % | 0.0 % | 0.02/0.42 | 97.3 % | 3.5 % | roads |  |
| 810 | x34_y0 | inner-ring | 1.465 | 0.86 | 4,4 | 93.9 % | 48.0 % | 0.0 % | 0.1 % | 0.0 % | 0.54/0.76 | 76.9 % | 4.3 % | - |  |
| 811 | x-34_y-15 | outer | 1.465 | 0.57 | 4,4 | 98.5 % | 30.1 % | 0.0 % | 1.4 % | 0.0 % | 0.26/0.64 | 97.9 % | 0.3 % | roads |  |
| 812 | x-33_y-14 | outer | 1.465 | 0.58 | 4,4 | 98.2 % | 30.0 % | 0.0 % | 0.8 % | 0.0 % | 0.21/0.60 | 97.8 % | 0.5 % | roads |  |
| 813 | x-9_y-4 | sonhos-boca | 1.465 | 0.42 | 8,4 | 96.6 % | 35.2 % | 0.8 % | 1.4 % | 0.0 % | 0.86/0.87 | 96.7 % | 3.3 % | - |  |
| 814 | x-11_y-17 | outer | 1.464 | 0.52 | 4,0 | 96.9 % | 32.1 % | 0.0 % | 1.9 % | 0.0 % | 0.14/0.43 | 94.2 % | 3.2 % | roads |  |
| 815 | x-43_y2 | south-strip | 1.464 | 0.69 | 4,4 | 92.0 % | 27.7 % | 0.0 % | 2.9 % | 0.0 % | 0.78/0.93 | 91.3 % | 28.3 % | - |  |
| 816 | x-58_y-1 | south-strip | 1.464 | 0.79 | 4,4 | 98.5 % | 32.2 % | 0.0 % | 2.4 % | 0.0 % | 0.49/0.93 | 98.6 % | 4.3 % | - |  |
| 817 | x3_y-5 | inner-ring | 1.463 | 0.79 | 0,4 | 96.6 % | 28.8 % | 0.0 % | 0.1 % | 0.0 % | 0.73/0.84 | 87.1 % | 0.8 % | - |  |
| 818 | x-2_y-12 | outer | 1.462 | 0.45 | 8,4 | 98.2 % | 25.2 % | 0.0 % | 0.3 % | 0.0 % | 0.52/0.63 | 98.1 % | 0.3 % | - |  |
| 819 | x35_y-16 | outer | 1.462 | 0.45 | 8,4 | 98.5 % | 25.1 % | 0.0 % | 2.9 % | 0.0 % | - | 98.2 % | 0.0 % | - |  |
| 820 | x-33_y-15 | outer | 1.461 | 0.61 | 8,4 | 99.2 % | 29.0 % | 0.0 % | 0.8 % | 0.0 % | 0.23/0.65 | 98.5 % | 0.7 % | roads |  |
| 821 | x12_y-11 | outer | 1.461 | 0.70 | 0,0 | 98.5 % | 26.4 % | 0.0 % | 0.5 % | 0.0 % | 0.00/0.33 | 98.1 % | 0.1 % | roads |  |
| 822 | x-1_y-5 | river-forest | 1.460 | 0.55 | 4,4 | 95.4 % | 19.6 % | 0.0 % | 0.3 % | 0.0 % | - | 94.1 % | 0.0 % | classes |  |
| 823 | x23_y-15 | outer | 1.460 | 0.73 | 4,4 | 98.1 % | 19.5 % | 0.0 % | 6.3 % | 0.0 % | - | 97.9 % | 5.8 % | classes |  |
| 824 | x40_y-15 | outer | 1.459 | 0.54 | 4,4 | 96.9 % | 20.8 % | 0.0 % | 3.4 % | 0.0 % | - | 96.3 % | 0.1 % | - |  |
| 825 | x-21_y-17 | outer | 1.459 | 0.64 | 4,4 | 98.0 % | 32.2 % | 0.0 % | 4.2 % | 0.0 % | 0.29/0.54 | 95.5 % | 2.8 % | roads |  |
| 826 | x-53_y-12 | outer | 1.459 | 0.52 | 0,-4 | 100.0 % | 11.5 % | 0.0 % | 3.7 % | 0.0 % | - | 100.0 % | 0.0 % | classes |  |
| 827 | x20_y-7 | outer | 1.459 | 0.68 | 0,-4 | 93.7 % | 25.7 % | 0.0 % | 0.0 % | 0.0 % | 0.03/0.31 | 91.0 % | 0.0 % | - |  |
| 828 | x3_y-11 | outer | 1.459 | 0.54 | 4,4 | 91.6 % | 31.5 % | 0.0 % | 0.6 % | 0.0 % | - | 89.8 % | 1.8 % | - |  |
| 829 | x11_y-11 | outer | 1.459 | 0.80 | 0,-4 | 96.5 % | 29.9 % | 0.0 % | 0.1 % | 0.0 % | 0.21/0.50 | 94.6 % | 2.6 % | roads |  |
| 830 | x-58_y-4 | river-forest | 1.458 | 0.74 | 4,4 | 99.3 % | 27.9 % | 0.0 % | 2.0 % | 0.0 % | 0.49/0.92 | 99.6 % | 6.8 % | - |  |
| 831 | x-28_y-3 | inner-ring | 1.458 | 0.73 | 4,4 | 97.9 % | 26.4 % | 0.0 % | 7.8 % | 0.0 % | 0.91/0.90 | 95.6 % | 3.9 % | - |  |
| 832 | x-11_y-9 | river-forest | 1.457 | 0.71 | 4,4 | 94.1 % | 35.1 % | 0.0 % | 1.0 % | 0.0 % | 0.44/0.65 | 90.9 % | 5.1 % | - |  |
| 833 | x24_y-11 | outer | 1.457 | 0.49 | 4,0 | 93.9 % | 24.1 % | 0.0 % | 0.9 % | 0.0 % | - | 95.0 % | 0.3 % | - |  |
| 834 | x13_y-12 | outer | 1.457 | 0.73 | 4,4 | 98.1 % | 28.4 % | 0.0 % | 4.1 % | 0.0 % | 0.51/0.68 | 95.6 % | 1.3 % | - |  |
| 835 | x-1_y-12 | river-forest | 1.457 | 0.72 | 0,-4 | 97.7 % | 28.8 % | 0.0 % | 0.0 % | 0.0 % | 0.23/0.59 | 97.1 % | 2.0 % | roads |  |
| 836 | x-62_y-14 | outer | 1.457 | 0.53 | 0,0 | 99.6 % | 13.4 % | 0.0 % | 4.0 % | 0.0 % | - | 99.6 % | 0.0 % | classes |  |
| 837 | x-8_y-3 | sonhos-boca | 1.457 | 0.71 | 4,0 | 94.9 % | 22.1 % | 0.0 % | 0.0 % | 0.0 % | - | 92.4 % | 0.0 % | - |  |
| 838 | x-45_y-3 | south-strip | 1.456 | 0.83 | 4,4 | 95.9 % | 30.3 % | 0.0 % | 0.9 % | 0.0 % | 0.75/0.88 | 88.5 % | 3.9 % | - |  |
| 839 | x6_y1 | inner-ring | 1.456 | 0.74 | 4,4 | 89.9 % | 44.0 % | 0.3 % | 5.9 % | 0.0 % | 0.81/0.87 | 89.5 % | 14.1 % | - |  |
| 840 | x-28_y1 | inner-ring | 1.455 | 0.72 | 4,4 | 91.3 % | 37.1 % | 0.0 % | 1.0 % | 0.0 % | 0.77/0.93 | 82.5 % | 25.2 % | - |  |
| 841 | x-51_y-14 | outer | 1.455 | 0.68 | 4,4 | 100.0 % | 10.6 % | 0.0 % | 3.1 % | 0.0 % | - | 100.0 % | 0.0 % | classes |  |
| 842 | x-55_y-9 | outer | 1.455 | 0.79 | 4,4 | 99.2 % | 8.5 % | 0.0 % | 0.5 % | 0.0 % | 0.34/0.82 | 98.6 % | 0.1 % | classes |  |
| 843 | x28_y-2 | river-forest | 1.454 | 0.86 | 4,4 | 94.0 % | 45.9 % | 0.0 % | 0.1 % | 0.0 % | 0.49/0.78 | 84.0 % | 2.9 % | - |  |
| 844 | x27_y-5 | outer | 1.454 | 0.63 | 4,4 | 95.3 % | 33.5 % | 0.0 % | 0.0 % | 0.0 % | 0.45/0.67 | 91.8 % | 0.1 % | - |  |
| 845 | x21_y-17 | outer | 1.453 | 0.64 | 8,4 | 97.2 % | 24.5 % | 0.0 % | 6.5 % | 0.0 % | 0.66/0.69 | 95.4 % | 9.3 % | - |  |
| 846 | x21_y-6 | outer | 1.453 | 0.76 | 4,4 | 90.7 % | 35.2 % | 0.0 % | 0.0 % | 0.0 % | - | 88.1 % | 0.0 % | - |  |
| 847 | x-52_y-15 | outer | 1.453 | 0.64 | 4,4 | 99.9 % | 10.8 % | 0.0 % | 2.9 % | 0.0 % | - | 100.0 % | 0.0 % | classes |  |
| 848 | x-5_y0 | sonhos-boca | 1.452 | 0.70 | 0,4 | 28.3 % | 42.6 % | 0.0 % | 2.5 % | 0.0 % | 0.66/0.81 | 9.8 % | 4.8 % | - |  |
| 849 | x-45_y-15 | outer | 1.452 | 0.63 | 4,4 | 98.8 % | 27.0 % | 0.0 % | 0.8 % | 0.0 % | 0.28/0.59 | 97.4 % | 0.0 % | roads |  |
| 850 | x-42_y-5 | river-forest | 1.452 | 0.61 | 4,8 | 93.6 % | 34.5 % | 0.0 % | 0.9 % | 0.0 % | 0.57/0.66 | 88.8 % | 1.1 % | - |  |
| 851 | x-58_y-2 | south-strip | 1.452 | 0.74 | 0,4 | 96.6 % | 36.8 % | 0.0 % | 1.9 % | 0.0 % | 0.60/0.95 | 93.6 % | 5.1 % | - |  |
| 852 | x38_y-5 | outer | 1.452 | 0.84 | 4,4 | 96.5 % | 26.8 % | 0.0 % | 1.1 % | 0.0 % | 0.78/0.91 | 93.2 % | 1.2 % | - |  |
| 853 | x34_y-4 | outer | 1.451 | 0.68 | 4,0 | 93.5 % | 25.1 % | 0.0 % | 0.3 % | 0.0 % | 0.15/0.71 | 93.3 % | 0.0 % | - |  |
| 854 | x-51_y-10 | outer | 1.451 | 0.67 | 0,-4 | 100.0 % | 9.0 % | 0.0 % | 2.0 % | 0.0 % | - | 100.0 % | 0.0 % | classes |  |
| 855 | x-22_y-15 | outer | 1.451 | 0.44 | 0,-4 | 99.4 % | 34.7 % | 0.0 % | 0.1 % | 0.0 % | 0.00/0.33 | 99.8 % | 0.1 % | roads |  |
| 856 | x-49_y-11 | outer | 1.450 | 0.52 | 8,0 | 98.4 % | 16.7 % | 0.0 % | 3.3 % | 0.0 % | - | 98.1 % | 0.0 % | classes |  |
| 857 | x-52_y-8 | outer | 1.450 | 0.56 | 0,0 | 100.0 % | 7.8 % | 0.0 % | 1.4 % | 0.0 % | - | 100.0 % | 0.0 % | classes |  |
| 858 | x-7_y-1 | sonhos-boca | 1.450 | 0.51 | 0,-12 | 93.6 % | 25.8 % | 0.0 % | 0.1 % | 0.0 % | - | 92.3 % | 0.0 % | - |  |
| 859 | x39_y-12 | outer | 1.450 | 0.74 | 0,0 | 99.6 % | 18.7 % | 0.0 % | 4.1 % | 0.0 % | 0.72/0.80 | 99.3 % | 0.2 % | classes |  |
| 860 | x-54_y-3 | south-strip | 1.449 | 0.78 | 4,4 | 98.5 % | 25.3 % | 0.0 % | 1.1 % | 0.0 % | 0.59/0.86 | 96.5 % | 4.0 % | - |  |
| 861 | x-24_y-14 | outer | 1.449 | 0.53 | 4,4 | 90.6 % | 44.7 % | 0.0 % | 0.5 % | 0.0 % | 0.58/0.70 | 86.4 % | 0.4 % | - |  |
| 862 | x-54_y-12 | outer | 1.447 | 0.67 | 4,0 | 100.0 % | 10.9 % | 0.0 % | 2.8 % | 0.0 % | - | 100.0 % | 0.0 % | classes |  |
| 863 | x-6_y-15 | outer | 1.447 | 0.73 | 4,4 | 96.8 % | 31.3 % | 0.0 % | 0.6 % | 0.0 % | 0.37/0.65 | 93.8 % | 3.9 % | - |  |
| 864 | x-62_y-15 | outer | 1.446 | 0.83 | 4,4 | 99.9 % | 10.4 % | 0.0 % | 2.3 % | 0.0 % | - | 99.8 % | 0.0 % | classes |  |
| 865 | x-63_y-16 | outer | 1.446 | 0.77 | 4,4 | 99.3 % | 10.7 % | 0.0 % | 2.0 % | 0.0 % | - | 99.3 % | 1.8 % | classes |  |
| 866 | x-52_y-12 | outer | 1.445 | 0.67 | 0,-4 | 100.0 % | 9.1 % | 0.0 % | 1.8 % | 0.0 % | - | 100.0 % | 0.0 % | classes |  |
| 867 | x-49_y-4 | river-forest | 1.444 | 0.60 | 4,4 | 93.5 % | 26.9 % | 0.0 % | 0.0 % | 0.0 % | - | 91.5 % | 0.3 % | - |  |
| 868 | x37_y0 | inner-ring | 1.444 | 0.74 | 4,4 | 94.9 % | 39.5 % | 0.0 % | 1.3 % | 0.0 % | 0.52/0.72 | 85.7 % | 6.2 % | - |  |
| 869 | x31_y0 | inner-ring | 1.443 | 0.72 | 4,4 | 93.4 % | 45.7 % | 0.0 % | 0.6 % | 0.0 % | 0.64/0.83 | 80.4 % | 6.8 % | - |  |
| 870 | x-24_y-6 | river-forest | 1.442 | 0.33 | 8,4 | 99.3 % | 41.9 % | 0.0 % | 0.0 % | 0.0 % | - | 99.7 % | 0.0 % | - |  |
| 871 | x-31_y-13 | outer | 1.442 | 0.65 | 4,4 | 94.5 % | 33.7 % | 0.0 % | 0.1 % | 0.0 % | 0.44/0.67 | 94.0 % | 1.7 % | - |  |
| 872 | x-52_y-17 | outer | 1.442 | 0.61 | 8,4 | 99.7 % | 12.0 % | 0.0 % | 2.7 % | 0.0 % | - | 99.8 % | 0.0 % | classes |  |
| 873 | x-45_y-4 | south-strip | 1.441 | 0.75 | 4,4 | 97.7 % | 31.4 % | 0.0 % | 0.8 % | 0.0 % | 0.57/0.84 | 92.6 % | 3.4 % | - |  |
| 874 | x-54_y-15 | outer | 1.441 | 0.65 | 4,4 | 100.0 % | 13.0 % | 0.0 % | 3.6 % | 0.0 % | - | 100.0 % | 0.0 % | classes |  |
| 875 | x-60_y-9 | outer | 1.440 | 0.75 | 4,4 | 99.5 % | 9.3 % | 0.0 % | 1.1 % | 0.0 % | - | 99.7 % | 0.5 % | classes |  |
| 876 | x34_y-6 | outer | 1.440 | 0.84 | 0,-4 | 94.4 % | 24.9 % | 0.0 % | 0.9 % | 0.0 % | - | 94.1 % | 0.0 % | - |  |
| 877 | x14_y-9 | outer | 1.440 | 0.77 | 0,-4 | 99.0 % | 21.8 % | 0.0 % | 0.3 % | 0.0 % | 0.70/0.95 | 98.8 % | 0.1 % | - |  |
| 878 | x7_y-6 | river-forest | 1.439 | 0.81 | 4,4 | 93.3 % | 35.2 % | 0.0 % | 0.4 % | 0.0 % | 0.48/0.56 | 88.9 % | 0.0 % | - |  |
| 879 | x-56_y-1 | south-strip | 1.439 | 0.77 | 4,4 | 94.2 % | 47.0 % | 0.0 % | 2.0 % | 0.0 % | 0.64/0.92 | 86.2 % | 5.7 % | - |  |
| 880 | x-50_y-16 | outer | 1.438 | 0.61 | 4,4 | 99.2 % | 13.8 % | 0.0 % | 2.3 % | 0.0 % | - | 98.6 % | 0.0 % | classes |  |
| 881 | x29_y-5 | outer | 1.438 | 0.71 | 4,4 | 94.4 % | 25.3 % | 0.0 % | 0.0 % | 0.0 % | - | 92.1 % | 0.0 % | - |  |
| 882 | x-49_y-2 | south-strip | 1.437 | 0.73 | 4,4 | 96.7 % | 25.7 % | 0.0 % | 0.3 % | 0.0 % | 0.78/0.90 | 93.2 % | 1.0 % | - |  |
| 883 | x-22_y1 | inner-ring | 1.436 | 0.71 | 4,8 | 90.5 % | 31.6 % | 0.0 % | 3.8 % | 0.0 % | 0.77/0.92 | 90.2 % | 37.6 % | - |  |
| 884 | x25_y-4 | outer | 1.436 | 0.76 | 4,4 | 89.6 % | 37.7 % | 0.0 % | 0.0 % | 0.0 % | - | 89.5 % | 0.0 % | - |  |
| 885 | x-11_y2 | inner-ring | 1.436 | 0.81 | 4,4 | 94.5 % | 40.1 % | 0.0 % | 6.6 % | 0.0 % | 0.55/0.80 | 92.1 % | 21.5 % | - |  |
| 886 | x-55_y-13 | outer | 1.435 | 0.75 | 4,4 | 100.0 % | 11.6 % | 0.0 % | 2.5 % | 0.0 % | - | 100.0 % | 0.0 % | classes |  |
| 887 | x8_y-16 | outer | 1.435 | 0.76 | 0,-4 | 97.0 % | 25.1 % | 0.0 % | 7.1 % | 0.0 % | - | 93.7 % | 16.0 % | - |  |
| 888 | x-61_y-11 | outer | 1.434 | 0.86 | 4,0 | 99.9 % | 12.4 % | 0.0 % | 2.7 % | 0.0 % | - | 99.8 % | 0.0 % | classes |  |
| 889 | x-51_y-17 | outer | 1.433 | 0.64 | 4,0 | 100.0 % | 11.3 % | 0.0 % | 2.3 % | 0.0 % | - | 100.0 % | 0.0 % | classes |  |
| 890 | x-46_y2 | south-strip | 1.433 | 0.67 | 4,8 | 95.2 % | 31.0 % | 0.0 % | 0.8 % | 0.0 % | 0.76/0.95 | 92.4 % | 7.5 % | - |  |
| 891 | x-44_y2 | south-strip | 1.433 | 0.67 | 8,8 | 93.4 % | 27.2 % | 0.0 % | 2.7 % | 0.0 % | 0.86/0.94 | 94.1 % | 15.6 % | - |  |
| 892 | x-48_y-14 | outer | 1.432 | 0.80 | 0,-4 | 99.6 % | 9.5 % | 0.0 % | 0.8 % | 0.0 % | 0.00/1.00 | 99.6 % | 0.0 % | classes |  |
| 893 | x-6_y-1 | sonhos-boca | 1.432 | 0.72 | 0,-4 | 95.0 % | 24.2 % | 0.0 % | 0.3 % | 0.0 % | - | 93.1 % | 0.0 % | - |  |
| 894 | x31_y-8 | outer | 1.431 | 0.71 | 0,-4 | 95.3 % | 25.8 % | 0.0 % | 2.2 % | 0.0 % | - | 94.8 % | 0.0 % | - |  |
| 895 | x-55_y-1 | south-strip | 1.431 | 0.80 | 4,4 | 96.5 % | 37.6 % | 0.0 % | 1.5 % | 0.0 % | 0.57/0.88 | 92.3 % | 4.7 % | - |  |
| 896 | x40_y-16 | outer | 1.431 | 0.68 | 0,4 | 97.6 % | 19.3 % | 0.0 % | 2.5 % | 0.0 % | - | 97.5 % | 0.0 % | classes |  |
| 897 | x-58_y-16 | outer | 1.430 | 0.78 | 4,4 | 100.0 % | 11.3 % | 0.0 % | 2.2 % | 0.0 % | - | 100.0 % | 0.0 % | classes |  |
| 898 | x6_y-6 | river-forest | 1.430 | 0.48 | 0,4 | 98.5 % | 27.8 % | 0.0 % | 4.6 % | 0.0 % | 0.32/0.34 | 93.4 % | 4.3 % | - |  |
| 899 | x-52_y-7 | outer | 1.430 | 0.68 | 4,0 | 95.7 % | 23.1 % | 0.0 % | 0.0 % | 0.0 % | - | 92.5 % | 0.0 % | - |  |
| 900 | x-32_y-15 | outer | 1.429 | 0.74 | 4,4 | 97.4 % | 30.4 % | 0.1 % | 0.4 % | 0.0 % | 0.43/0.69 | 96.2 % | 0.4 % | - |  |
| 901 | x36_y-3 | river-forest | 1.429 | 0.81 | 4,4 | 97.5 % | 33.5 % | 0.0 % | 0.3 % | 0.0 % | 0.60/0.87 | 92.5 % | 0.3 % | - |  |
| 902 | x40_y-10 | outer | 1.429 | 0.60 | 4,4 | 99.6 % | 14.8 % | 0.0 % | 2.9 % | 0.0 % | 0.25/0.92 | 98.9 % | 0.1 % | classes |  |
| 903 | x-59_y-10 | outer | 1.429 | 0.79 | 4,4 | 99.7 % | 11.0 % | 0.0 % | 1.8 % | 0.0 % | 0.10/0.88 | 99.8 % | 1.0 % | classes |  |
| 904 | x20_y-11 | outer | 1.429 | 0.69 | 4,4 | 96.9 % | 19.3 % | 0.0 % | 1.8 % | 0.0 % | - | 97.6 % | 0.0 % | classes |  |
| 905 | x-19_y-7 | outer | 1.429 | 0.85 | 4,4 | 98.2 % | 26.4 % | 0.0 % | 2.8 % | 0.0 % | 0.65/0.89 | 93.9 % | 16.1 % | - |  |
| 906 | x-52_y-11 | outer | 1.428 | 0.81 | 4,4 | 99.7 % | 8.7 % | 0.0 % | 0.3 % | 0.0 % | - | 99.6 % | 0.0 % | classes |  |
| 907 | x-33_y-12 | outer | 1.428 | 0.70 | 4,4 | 96.8 % | 32.2 % | 0.0 % | 0.6 % | 0.0 % | 0.31/0.59 | 94.7 % | 3.8 % | roads |  |
| 908 | x-14_y-14 | outer | 1.428 | 0.69 | 4,4 | 99.2 % | 29.8 % | 0.0 % | 3.1 % | 0.0 % | 0.25/0.57 | 99.3 % | 4.3 % | roads |  |
| 909 | x-34_y-14 | outer | 1.428 | 0.43 | 8,4 | 98.0 % | 33.7 % | 0.0 % | 0.3 % | 0.0 % | 0.49/0.63 | 96.9 % | 2.2 % | - |  |
| 910 | x-8_y-15 | outer | 1.427 | 0.71 | 0,-4 | 98.9 % | 28.9 % | 0.0 % | 0.5 % | 0.0 % | 0.17/0.53 | 98.5 % | 1.7 % | roads |  |
| 911 | x23_y-1 | inner-ring | 1.427 | 0.81 | 4,4 | 93.2 % | 44.1 % | 0.0 % | 0.5 % | 0.0 % | 0.78/0.93 | 84.9 % | 0.2 % | - |  |
| 912 | x24_y2 | inner-ring | 1.427 | 0.05 | 32,-16 | 2.7 % | 10.6 % | 0.0 % | 41.8 % | 0.0 % | - | 7.3 % | 0.0 % | - |  |
| 913 | x-59_y-16 | outer | 1.427 | 0.73 | 0,-4 | 100.0 % | 8.6 % | 0.0 % | 0.6 % | 0.0 % | - | 100.0 % | 0.0 % | classes |  |
| 914 | x-24_y-2 | inner-ring | 1.426 | 0.72 | 4,4 | 92.7 % | 40.8 % | 0.0 % | 2.7 % | 0.0 % | 0.87/0.95 | 83.1 % | 14.5 % | - |  |
| 915 | x19_y-6 | outer | 1.426 | 0.58 | 4,0 | 92.0 % | 32.8 % | 0.0 % | 0.0 % | 0.0 % | - | 90.6 % | 0.0 % | - |  |
| 916 | x-44_y-1 | south-strip | 1.426 | 0.64 | 4,4 | 96.5 % | 35.6 % | 0.0 % | 2.8 % | 0.0 % | 0.39/0.74 | 92.9 % | 18.5 % | - |  |
| 917 | x-49_y-10 | outer | 1.426 | 0.50 | 4,4 | 93.6 % | 33.1 % | 0.0 % | 2.9 % | 0.0 % | 0.49/0.36 | 93.3 % | 1.0 % | - |  |
| 918 | x35_y0 | inner-ring | 1.425 | 0.76 | 4,4 | 95.7 % | 43.6 % | 0.0 % | 0.3 % | 0.0 % | 0.57/0.81 | 83.2 % | 3.8 % | - |  |
| 919 | x-24_y-12 | outer | 1.425 | 0.43 | 4,8 | 97.7 % | 39.5 % | 0.0 % | 0.1 % | 0.0 % | 0.37/0.56 | 97.2 % | 0.1 % | - |  |
| 920 | x35_y-3 | river-forest | 1.425 | 0.84 | 4,4 | 97.1 % | 37.9 % | 0.0 % | 0.3 % | 0.0 % | 0.41/0.76 | 93.0 % | 0.5 % | - |  |
| 921 | x-63_y-13 | outer | 1.424 | 0.75 | 4,4 | 100.0 % | 9.9 % | 0.0 % | 1.1 % | 0.0 % | - | 100.0 % | 0.0 % | classes |  |
| 922 | x-13_y-17 | outer | 1.424 | 0.65 | 4,4 | 99.6 % | 28.1 % | 0.0 % | 0.1 % | 0.0 % | 0.10/0.48 | 99.6 % | 0.9 % | roads |  |
| 923 | x-59_y-8 | outer | 1.423 | 0.62 | 4,4 | 99.7 % | 10.4 % | 0.0 % | 1.1 % | 0.0 % | - | 99.9 % | 0.5 % | classes |  |
| 924 | x14_y-11 | outer | 1.423 | 0.85 | 8,4 | 97.8 % | 30.6 % | 0.0 % | 1.7 % | 0.0 % | 0.46/0.71 | 94.6 % | 5.4 % | - |  |
| 925 | x-53_y-17 | outer | 1.422 | 0.71 | 4,4 | 98.4 % | 14.1 % | 0.0 % | 0.8 % | 0.0 % | - | 98.4 % | 0.0 % | classes |  |
| 926 | x29_y-8 | outer | 1.422 | 0.37 | 0,-4 | 98.8 % | 40.6 % | 0.1 % | 0.5 % | 0.0 % | - | 97.7 % | 0.0 % | - |  |
| 927 | x37_y-2 | river-forest | 1.422 | 0.78 | 4,4 | 95.0 % | 42.4 % | 0.0 % | 1.0 % | 0.0 % | 0.67/0.86 | 86.2 % | 1.9 % | - |  |
| 928 | x-43_y-13 | outer | 1.422 | 0.56 | 0,-4 | 93.8 % | 30.1 % | 0.0 % | 1.8 % | 0.0 % | 0.75/0.75 | 93.4 % | 0.5 % | - |  |
| 929 | x26_y-3 | river-forest | 1.422 | 0.77 | 4,4 | 92.6 % | 32.6 % | 0.0 % | 0.0 % | 0.0 % | 0.88/0.63 | 90.0 % | 0.0 % | - |  |
| 930 | x-51_y-3 | south-strip | 1.422 | 0.80 | 4,4 | 94.8 % | 34.8 % | 0.0 % | 0.8 % | 0.0 % | 0.69/0.86 | 93.0 % | 0.6 % | - |  |
| 931 | x10_y-6 | outer | 1.422 | 0.70 | 4,4 | 96.2 % | 27.1 % | 0.0 % | 0.4 % | 0.0 % | 0.49/0.60 | 93.8 % | 2.4 % | - |  |
| 932 | x-12_y-13 | outer | 1.421 | 0.68 | 4,4 | 97.7 % | 30.8 % | 0.0 % | 0.8 % | 0.0 % | 0.42/0.71 | 95.3 % | 4.5 % | - |  |
| 933 | x-3_y-9 | river-forest | 1.421 | 0.45 | 0,-8 | 97.9 % | 24.3 % | 0.0 % | 0.3 % | 0.0 % | - | 98.1 % | 0.0 % | - |  |
| 934 | x-57_y-14 | outer | 1.421 | 0.77 | 0,-4 | 99.2 % | 14.1 % | 0.0 % | 1.8 % | 0.0 % | - | 99.0 % | 0.0 % | classes |  |
| 935 | x-49_y-15 | outer | 1.421 | 0.63 | 8,4 | 99.3 % | 13.1 % | 0.0 % | 1.5 % | 0.0 % | - | 99.3 % | 0.0 % | classes |  |
| 936 | x-47_y-14 | outer | 1.420 | 0.78 | 4,4 | 100.0 % | 12.9 % | 0.0 % | 2.4 % | 0.0 % | 0.24/0.87 | 99.9 % | 0.0 % | classes |  |
| 937 | x41_y-4 | outer | 1.420 | 0.84 | 4,4 | 98.2 % | 24.8 % | 0.0 % | 0.5 % | 0.0 % | 0.73/0.90 | 96.1 % | 0.9 % | - |  |
| 938 | x19_y-8 | outer | 1.420 | 0.64 | 0,-4 | 94.9 % | 25.8 % | 0.0 % | 0.0 % | 0.0 % | 0.00/0.05 | 92.4 % | 0.0 % | - |  |
| 939 | x-60_y-17 | outer | 1.419 | 0.53 | 8,4 | 99.6 % | 18.2 % | 0.0 % | 1.8 % | 0.0 % | 0.65/0.80 | 99.7 % | 4.8 % | classes |  |
| 940 | x-49_y1 | south-strip | 1.419 | 0.69 | 8,4 | 95.8 % | 39.8 % | 0.0 % | 0.9 % | 0.0 % | 0.66/0.94 | 91.4 % | 2.0 % | - |  |
| 941 | x5_y-17 | river-forest | 1.418 | 0.70 | 4,4 | 98.3 % | 19.5 % | 0.0 % | 2.4 % | 0.0 % | - | 96.8 % | 0.3 % | classes |  |
| 942 | x-53_y-10 | outer | 1.417 | 0.78 | 4,0 | 100.0 % | 9.3 % | 0.0 % | 0.5 % | 0.0 % | - | 100.0 % | 0.0 % | classes |  |
| 943 | x19_y-7 | outer | 1.417 | 0.74 | -4,-4 | 91.9 % | 34.9 % | 0.0 % | 0.0 % | 0.0 % | - | 89.6 % | 0.0 % | - |  |
| 944 | x-31_y-17 | outer | 1.416 | 0.56 | 0,-4 | 99.7 % | 30.7 % | 0.0 % | 0.8 % | 0.0 % | 0.27/0.67 | 99.7 % | 0.2 % | roads |  |
| 945 | x-53_y-14 | outer | 1.416 | 0.70 | 4,0 | 99.9 % | 12.6 % | 0.0 % | 1.8 % | 0.0 % | - | 99.6 % | 0.0 % | classes |  |
| 946 | x-58_y-14 | outer | 1.416 | 0.74 | 0,-4 | 99.6 % | 12.5 % | 0.0 % | 1.5 % | 0.0 % | - | 99.7 % | 0.2 % | classes |  |
| 947 | x30_y-12 | outer | 1.415 | 0.71 | 0,-4 | 94.2 % | 26.8 % | 0.0 % | 0.5 % | 0.0 % | - | 94.3 % | 0.0 % | - |  |
| 948 | x-61_y-14 | outer | 1.415 | 0.69 | 4,4 | 99.7 % | 12.9 % | 0.0 % | 1.8 % | 0.0 % | - | 99.7 % | 0.2 % | classes |  |
| 949 | x-37_y-16 | outer | 1.415 | 0.68 | 0,4 | 96.9 % | 32.1 % | 0.0 % | 0.1 % | 0.0 % | 0.26/0.52 | 95.8 % | 0.2 % | roads |  |
| 950 | x-6_y-3 | sonhos-boca | 1.414 | 0.65 | 4,8 | 98.4 % | 20.2 % | 0.0 % | 0.1 % | 0.0 % | 0.67/0.80 | 97.6 % | 2.1 % | - |  |
| 951 | x-28_y-12 | outer | 1.414 | 0.32 | 8,4 | 100.0 % | 44.8 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | 0.0 % | - |  |
| 952 | x32_y-8 | outer | 1.414 | 0.69 | 4,4 | 94.7 % | 25.0 % | 0.0 % | 0.1 % | 0.0 % | - | 94.5 % | 0.0 % | - |  |
| 953 | x36_y-17 | outer | 1.413 | 0.75 | 0,-4 | 96.6 % | 21.1 % | 0.0 % | 0.8 % | 0.0 % | - | 95.9 % | 0.0 % | - |  |
| 954 | x-46_y-10 | outer | 1.413 | 0.58 | 4,4 | 98.4 % | 31.4 % | 0.0 % | 0.3 % | 0.0 % | 0.28/0.63 | 98.8 % | 0.0 % | roads |  |
| 955 | x13_y-13 | outer | 1.413 | 0.80 | 4,4 | 99.6 % | 26.7 % | 0.0 % | 1.3 % | 0.0 % | 0.37/0.73 | 98.5 % | 9.1 % | - |  |
| 956 | x17_y-4 | inner-ring | 1.413 | 0.57 | 4,4 | 90.7 % | 36.8 % | 0.0 % | 0.0 % | 0.0 % | - | 90.5 % | 0.0 % | - |  |
| 957 | x-58_y-17 | outer | 1.413 | 0.50 | 4,4 | 99.7 % | 13.9 % | 0.0 % | 2.0 % | 0.0 % | - | 99.5 % | 0.0 % | classes |  |
| 958 | x31_y-14 | outer | 1.413 | 0.78 | 4,4 | 96.9 % | 22.3 % | 0.0 % | 0.9 % | 0.0 % | - | 94.4 % | 0.0 % | - |  |
| 959 | x-53_y-16 | outer | 1.412 | 0.54 | 8,0 | 99.7 % | 11.8 % | 0.0 % | 1.0 % | 0.0 % | - | 99.6 % | 0.0 % | classes |  |
| 960 | x-43_y-16 | outer | 1.411 | 0.44 | 4,4 | 100.0 % | 22.8 % | 0.0 % | 0.6 % | 0.0 % | - | 100.0 % | 0.0 % | - |  |
| 961 | x-33_y-17 | outer | 1.411 | 0.64 | 4,4 | 98.0 % | 31.7 % | 0.0 % | 0.3 % | 0.0 % | 0.30/0.62 | 97.4 % | 0.2 % | roads |  |
| 962 | x12_y-12 | outer | 1.410 | 0.49 | 8,8 | 97.1 % | 27.5 % | 0.0 % | 4.5 % | 0.0 % | 0.48/0.50 | 96.8 % | 3.3 % | - |  |
| 963 | x7_y-17 | outer | 1.410 | 0.76 | 4,4 | 98.4 % | 18.7 % | 0.0 % | 4.7 % | 0.0 % | - | 96.8 % | 12.3 % | classes |  |
| 964 | x-34_y-7 | outer | 1.410 | 0.45 | 0,4 | 95.0 % | 33.9 % | 0.0 % | 0.1 % | 0.0 % | 0.79/0.74 | 95.2 % | 0.4 % | - |  |
| 965 | x-54_y-17 | outer | 1.409 | 0.86 | 4,4 | 99.9 % | 11.5 % | 0.0 % | 1.0 % | 0.0 % | - | 99.8 % | 0.0 % | classes |  |
| 966 | x-9_y-10 | outer | 1.409 | 0.45 | 4,0 | 96.3 % | 31.7 % | 0.0 % | 0.0 % | 0.0 % | - | 95.0 % | 0.0 % | - |  |
| 967 | x-8_y-14 | outer | 1.409 | 0.60 | 4,4 | 97.1 % | 31.5 % | 0.0 % | 2.4 % | 0.0 % | 0.54/0.71 | 95.4 % | 3.3 % | - |  |
| 968 | x-43_y-12 | outer | 1.409 | 0.44 | 4,4 | 98.6 % | 32.2 % | 0.0 % | 1.5 % | 0.0 % | 0.40/0.47 | 98.2 % | 1.2 % | - |  |
| 969 | x-42_y2 | inner-ring | 1.408 | 0.72 | 4,8 | 93.8 % | 30.5 % | 0.0 % | 5.0 % | 0.0 % | 0.75/0.89 | 92.8 % | 30.0 % | - |  |
| 970 | x-49_y-12 | outer | 1.408 | 0.51 | 8,-4 | 99.6 % | 12.2 % | 0.0 % | 1.0 % | 0.0 % | - | 99.8 % | 0.0 % | classes |  |
| 971 | x-56_y-11 | outer | 1.408 | 0.78 | 0,-4 | 100.0 % | 11.2 % | 0.0 % | 1.0 % | 0.0 % | - | 100.0 % | 0.0 % | classes |  |
| 972 | x-53_y-8 | outer | 1.408 | 0.75 | 4,4 | 98.7 % | 13.1 % | 0.0 % | 0.3 % | 0.0 % | 0.35/0.89 | 99.2 % | 0.0 % | classes |  |
| 973 | x-35_y-2 | inner-ring | 1.408 | 0.73 | 4,4 | 96.9 % | 35.4 % | 0.0 % | 0.4 % | 0.0 % | 0.70/0.85 | 85.4 % | 6.1 % | - |  |
| 974 | x9_y-16 | outer | 1.408 | 0.51 | 8,8 | 96.8 % | 22.1 % | 0.0 % | 4.9 % | 0.0 % | - | 95.9 % | 14.6 % | - |  |
| 975 | x-7_y-4 | sonhos-boca | 1.408 | 0.56 | 8,8 | 95.0 % | 31.4 % | 0.0 % | 1.3 % | 0.0 % | 0.68/0.81 | 93.5 % | 6.6 % | - |  |
| 976 | x-52_y-9 | outer | 1.407 | 0.73 | 0,-4 | 99.9 % | 10.2 % | 0.0 % | 0.3 % | 0.0 % | - | 99.8 % | 0.0 % | classes |  |
| 977 | x-56_y-13 | outer | 1.406 | 0.81 | 4,4 | 100.0 % | 11.2 % | 0.0 % | 0.9 % | 0.0 % | - | 100.0 % | 0.0 % | classes |  |
| 978 | x-20_y-7 | outer | 1.406 | 0.68 | 4,4 | 96.7 % | 34.1 % | 0.0 % | 4.1 % | 0.0 % | 0.48/0.69 | 93.0 % | 15.7 % | - |  |
| 979 | x-56_y-15 | outer | 1.405 | 0.56 | 4,0 | 99.7 % | 18.8 % | 0.0 % | 4.2 % | 0.0 % | - | 99.7 % | 0.0 % | classes |  |
| 980 | x28_y-5 | outer | 1.405 | 0.42 | 0,-4 | 95.7 % | 37.4 % | 0.0 % | 0.0 % | 0.0 % | - | 95.7 % | 0.0 % | - |  |
| 981 | x-40_y-13 | outer | 1.404 | 0.38 | 8,0 | 99.6 % | 36.2 % | 0.0 % | 0.3 % | 0.0 % | - | 99.3 % | 0.0 % | - |  |
| 982 | x-30_y-10 | outer | 1.404 | 0.32 | 0,-8 | 99.7 % | 45.6 % | 0.0 % | 0.0 % | 0.0 % | - | 99.8 % | 0.0 % | - |  |
| 983 | x14_y-15 | outer | 1.404 | 0.76 | 4,4 | 99.2 % | 31.6 % | 0.0 % | 5.0 % | 0.0 % | 0.11/0.63 | 98.7 % | 33.6 % | roads |  |
| 984 | x-55_y-15 | outer | 1.404 | 0.62 | 4,4 | 99.7 % | 18.0 % | 0.0 % | 3.8 % | 0.0 % | - | 99.9 % | 0.0 % | classes |  |
| 985 | x23_y-11 | outer | 1.404 | 0.75 | 0,-4 | 95.7 % | 24.9 % | 0.0 % | 0.4 % | 0.0 % | - | 94.1 % | 0.0 % | - |  |
| 986 | x15_y-16 | outer | 1.403 | 0.61 | 8,8 | 100.0 % | 40.1 % | 0.0 % | 18.6 % | 0.0 % | 0.47/0.69 | 99.9 % | 35.9 % | missing |  |
| 987 | x-32_y1 | inner-ring | 1.403 | 0.70 | 4,4 | 96.9 % | 34.3 % | 0.0 % | 3.1 % | 0.0 % | 0.60/0.83 | 95.2 % | 8.7 % | - |  |
| 988 | x-49_y-14 | outer | 1.402 | 0.87 | 0,-4 | 100.0 % | 11.0 % | 0.0 % | 0.5 % | 0.0 % | - | 99.8 % | 0.0 % | classes |  |
| 989 | x-27_y-12 | outer | 1.402 | 0.33 | 4,4 | 99.7 % | 44.6 % | 0.0 % | 0.0 % | 0.0 % | - | 99.6 % | 0.0 % | - |  |
| 990 | x33_y-8 | outer | 1.402 | 0.76 | 4,4 | 94.4 % | 25.8 % | 0.0 % | 0.0 % | 0.0 % | - | 95.2 % | 0.0 % | - |  |
| 991 | x-43_y0 | south-strip | 1.402 | 0.75 | 4,4 | 93.9 % | 44.8 % | 0.0 % | 0.3 % | 0.0 % | 0.50/0.93 | 93.7 % | 10.8 % | - |  |
| 992 | x-44_y-14 | outer | 1.402 | 0.51 | 8,4 | 96.6 % | 30.9 % | 0.0 % | 0.4 % | 0.0 % | 0.40/0.57 | 94.6 % | 0.8 % | - |  |
| 993 | x38_y-4 | outer | 1.402 | 0.79 | 4,4 | 100.0 % | 20.8 % | 0.0 % | 0.4 % | 0.0 % | 0.70/0.90 | 99.5 % | 0.2 % | - |  |
| 994 | x-54_y-1 | south-strip | 1.401 | 0.74 | 4,4 | 96.0 % | 39.7 % | 0.0 % | 2.8 % | 0.0 % | 0.66/0.85 | 91.5 % | 4.3 % | - |  |
| 995 | x-32_y-5 | river-forest | 1.401 | 0.79 | 4,4 | 96.1 % | 31.2 % | 0.0 % | 0.8 % | 0.0 % | 0.54/0.74 | 92.7 % | 10.6 % | - |  |
| 996 | x-53_y-15 | outer | 1.401 | 0.66 | 0,0 | 100.0 % | 14.0 % | 0.0 % | 2.0 % | 0.0 % | - | 100.0 % | 0.0 % | classes |  |
| 997 | x-28_y-17 | outer | 1.400 | 0.61 | 0,-4 | 98.4 % | 33.9 % | 0.0 % | 0.6 % | 0.0 % | 0.33/0.68 | 97.6 % | 0.3 % | roads |  |
| 998 | x20_y-13 | outer | 1.400 | 0.73 | 4,8 | 97.6 % | 38.2 % | 0.0 % | 5.9 % | 0.0 % | 0.00/0.74 | 97.2 % | 56.2 % | roads |  |
| 999 | x-58_y-15 | outer | 1.400 | 0.72 | 4,4 | 99.5 % | 13.5 % | 0.0 % | 0.9 % | 0.0 % | - | 99.3 % | 0.0 % | classes |  |
| 1000 | x-42_y-4 | inner-ring | 1.398 | 0.75 | 4,4 | 95.8 % | 39.2 % | 0.0 % | 0.8 % | 0.0 % | 0.56/0.79 | 87.8 % | 8.6 % | - |  |
| 1001 | x-34_y-13 | outer | 1.398 | 0.46 | 4,4 | 98.7 % | 34.7 % | 0.0 % | 1.3 % | 0.0 % | 0.26/0.47 | 98.3 % | 2.2 % | roads |  |
| 1002 | x-57_y-13 | outer | 1.397 | 0.81 | 4,4 | 100.0 % | 10.8 % | 0.0 % | 0.3 % | 0.0 % | - | 100.0 % | 0.0 % | classes |  |
| 1003 | x35_y-12 | outer | 1.397 | 0.71 | 4,0 | 96.8 % | 22.9 % | 0.0 % | 0.6 % | 0.0 % | - | 95.1 % | 0.0 % | - |  |
| 1004 | x-55_y-17 | outer | 1.397 | 0.78 | 4,4 | 99.9 % | 11.5 % | 0.0 % | 0.4 % | 0.0 % | - | 99.8 % | 0.0 % | classes |  |
| 1005 | x-62_y-16 | outer | 1.397 | 0.84 | 4,4 | 99.2 % | 12.1 % | 0.0 % | 1.5 % | 0.0 % | - | 99.5 % | 6.8 % | classes |  |
| 1006 | x-57_y-12 | outer | 1.396 | 0.82 | 4,4 | 99.9 % | 10.7 % | 0.0 % | 0.0 % | 0.0 % | 0.15/0.27 | 99.9 % | 0.0 % | classes |  |
| 1007 | x-54_y-10 | outer | 1.395 | 0.71 | 0,0 | 99.9 % | 12.3 % | 0.0 % | 0.8 % | 0.0 % | - | 99.9 % | 0.0 % | classes |  |
| 1008 | x-49_y-16 | outer | 1.394 | 0.69 | 0,0 | 99.9 % | 13.2 % | 0.0 % | 1.1 % | 0.0 % | - | 99.9 % | 0.0 % | classes |  |
| 1009 | x26_y-6 | outer | 1.394 | 0.81 | 0,0 | 96.0 % | 25.8 % | 0.0 % | 0.0 % | 0.0 % | - | 92.8 % | 0.0 % | - |  |
| 1010 | x-12_y-17 | outer | 1.393 | 0.69 | 0,-4 | 99.1 % | 31.4 % | 0.0 % | 1.0 % | 0.0 % | 0.07/0.40 | 98.5 % | 2.3 % | roads |  |
| 1011 | x6_y-9 | outer | 1.393 | 0.68 | 4,4 | 98.5 % | 29.9 % | 0.0 % | 1.7 % | 0.0 % | 0.57/0.89 | 96.6 % | 12.2 % | - |  |
| 1012 | x-27_y-4 | inner-ring | 1.393 | 0.74 | 4,4 | 89.7 % | 46.4 % | 0.0 % | 0.4 % | 0.0 % | 0.79/0.85 | 81.8 % | 13.8 % | - |  |
| 1013 | x-50_y-15 | outer | 1.393 | 0.79 | 4,0 | 100.0 % | 13.9 % | 0.0 % | 1.4 % | 0.0 % | - | 99.6 % | 0.0 % | classes |  |
| 1014 | x-6_y-8 | outer | 1.393 | 0.79 | 4,4 | 95.3 % | 26.6 % | 0.0 % | 0.0 % | 0.0 % | - | 93.5 % | 0.0 % | - |  |
| 1015 | x8_y-15 | outer | 1.393 | 0.64 | 0,-4 | 97.9 % | 24.0 % | 0.0 % | 2.7 % | 0.0 % | - | 96.2 % | 0.2 % | - |  |
| 1016 | x-4_y-3 | sonhos-boca | 1.393 | 0.81 | 0,-4 | 97.5 % | 19.1 % | 0.0 % | 0.0 % | 0.0 % | 0.81/0.81 | 96.8 % | 0.1 % | classes |  |
| 1017 | x2_y-6 | inner-ring | 1.392 | 0.74 | 4,4 | 98.2 % | 22.7 % | 0.0 % | 0.3 % | 0.0 % | 0.68/0.77 | 96.1 % | 0.9 % | - |  |
| 1018 | x39_y0 | inner-ring | 1.392 | 0.80 | 4,4 | 93.3 % | 46.0 % | 0.0 % | 0.6 % | 0.0 % | 0.61/0.69 | 79.8 % | 6.7 % | - |  |
| 1019 | x-23_y1 | inner-ring | 1.391 | 0.76 | 4,8 | 91.9 % | 32.8 % | 0.0 % | 5.2 % | 0.0 % | 0.85/0.93 | 93.9 % | 29.5 % | - |  |
| 1020 | x35_y-4 | outer | 1.391 | 0.62 | 0,0 | 95.8 % | 24.4 % | 0.0 % | 0.0 % | 0.0 % | - | 94.9 % | 0.0 % | - |  |
| 1021 | x-10_y-12 | outer | 1.390 | 0.65 | 4,4 | 98.2 % | 32.0 % | 0.0 % | 0.6 % | 0.0 % | 0.24/0.51 | 96.9 % | 1.0 % | roads |  |
| 1022 | x-43_y-11 | outer | 1.390 | 0.45 | 4,4 | 96.9 % | 36.4 % | 0.1 % | 1.0 % | 0.0 % | 0.44/0.52 | 96.0 % | 1.3 % | - |  |
| 1023 | x27_y-10 | outer | 1.389 | 0.81 | 0,-4 | 95.8 % | 24.1 % | 0.0 % | 0.3 % | 0.0 % | - | 95.9 % | 0.0 % | - |  |
| 1024 | x-12_y-9 | river-forest | 1.388 | 0.68 | 4,4 | 95.4 % | 38.7 % | 0.0 % | 1.1 % | 0.0 % | 0.44/0.61 | 90.6 % | 4.1 % | - |  |
| 1025 | x23_y-6 | outer | 1.388 | 0.50 | 4,4 | 98.9 % | 32.6 % | 0.0 % | 0.0 % | 0.0 % | 0.00/0.36 | 98.4 % | 0.0 % | roads |  |
| 1026 | x-25_y-2 | inner-ring | 1.387 | 0.78 | 4,4 | 96.1 % | 38.9 % | 0.0 % | 2.3 % | 0.0 % | 0.76/0.87 | 82.7 % | 15.0 % | - |  |
| 1027 | x-54_y-16 | outer | 1.387 | 0.81 | 0,-4 | 100.0 % | 12.9 % | 0.0 % | 0.8 % | 0.0 % | - | 99.9 % | 0.0 % | classes |  |
| 1028 | x33_y-4 | outer | 1.387 | 0.55 | 0,-8 | 95.0 % | 26.5 % | 0.0 % | 0.1 % | 0.0 % | 0.76/0.78 | 95.1 % | 0.0 % | - |  |
| 1029 | x36_y-11 | outer | 1.387 | 0.65 | 4,4 | 98.1 % | 20.3 % | 0.0 % | 0.4 % | 0.0 % | - | 95.6 % | 0.0 % | - |  |
| 1030 | x-56_y-12 | outer | 1.386 | 0.69 | 4,0 | 100.0 % | 12.9 % | 0.0 % | 0.8 % | 0.0 % | - | 100.0 % | 0.0 % | classes |  |
| 1031 | x-21_y-8 | outer | 1.386 | 0.42 | 0,0 | 96.9 % | 34.7 % | 0.0 % | 0.5 % | 0.0 % | 0.69/0.76 | 96.5 % | 13.0 % | - |  |
| 1032 | x36_y-8 | outer | 1.386 | 0.81 | 0,0 | 97.4 % | 20.4 % | 0.0 % | 0.3 % | 0.0 % | - | 96.7 % | 0.0 % | - |  |
| 1033 | x8_y-10 | outer | 1.386 | 0.73 | 4,4 | 93.7 % | 26.7 % | 0.0 % | 1.9 % | 0.0 % | 0.92/0.84 | 93.2 % | 15.8 % | - |  |
| 1034 | x-49_y-9 | outer | 1.386 | 0.44 | 0,-4 | 99.0 % | 29.0 % | 0.0 % | 1.4 % | 0.0 % | - | 99.4 % | 0.0 % | - |  |
| 1035 | x11_y-17 | outer | 1.386 | 0.81 | 0,-4 | 98.0 % | 23.7 % | 0.0 % | 3.7 % | 0.0 % | - | 97.8 % | 2.6 % | - |  |
| 1036 | x34_y-11 | outer | 1.386 | 0.54 | 8,0 | 98.6 % | 20.2 % | 0.0 % | 2.0 % | 0.0 % | - | 98.1 % | 0.0 % | - |  |
| 1037 | x30_y-15 | outer | 1.386 | 0.75 | 4,4 | 98.3 % | 18.0 % | 0.0 % | 0.1 % | 0.0 % | - | 97.0 % | 0.2 % | classes |  |
| 1038 | x22_y2 | inner-ring | 1.385 | 0.06 | -20,-24 | 3.5 % | 5.8 % | 0.0 % | 68.8 % | 0.0 % | - | 11.5 % | 0.0 % | - |  |
| 1039 | x14_y-12 | outer | 1.385 | 0.68 | 4,4 | 99.7 % | 30.6 % | 0.0 % | 4.7 % | 0.0 % | 0.59/0.82 | 99.3 % | 6.2 % | - |  |
| 1040 | x-49_y-6 | outer | 1.385 | 0.53 | 0,-4 | 95.4 % | 26.8 % | 0.0 % | 0.9 % | 0.0 % | - | 95.7 % | 0.0 % | - |  |
| 1041 | x-17_y-17 | outer | 1.384 | 0.69 | 4,4 | 99.7 % | 30.5 % | 0.0 % | 1.0 % | 0.0 % | 0.21/0.59 | 100.0 % | 5.8 % | roads |  |
| 1042 | x-25_y-17 | outer | 1.384 | 0.49 | 4,8 | 99.0 % | 35.3 % | 0.0 % | 0.6 % | 0.0 % | 0.23/0.62 | 98.4 % | 3.9 % | roads |  |
| 1043 | x-4_y-14 | outer | 1.384 | 0.70 | 4,4 | 98.4 % | 30.9 % | 0.0 % | 0.1 % | 0.0 % | 0.09/0.37 | 97.8 % | 0.2 % | roads |  |
| 1044 | x-23_y-5 | river-forest | 1.383 | 0.79 | 0,-4 | 92.0 % | 35.2 % | 0.0 % | 0.0 % | 0.0 % | - | 92.4 % | 0.1 % | - |  |
| 1045 | x-38_y-5 | river-forest | 1.383 | 0.66 | 4,0 | 95.5 % | 25.9 % | 0.0 % | 0.6 % | 0.0 % | 0.27/0.74 | 95.4 % | 1.3 % | - |  |
| 1046 | x39_y-10 | outer | 1.383 | 0.56 | 0,4 | 98.9 % | 20.0 % | 0.0 % | 2.3 % | 0.0 % | 0.59/0.56 | 98.5 % | 0.0 % | - |  |
| 1047 | x-6_y-11 | outer | 1.383 | 0.71 | 4,4 | 97.4 % | 22.9 % | 0.0 % | 0.3 % | 0.0 % | - | 94.5 % | 0.1 % | - |  |
| 1048 | x-44_y-8 | outer | 1.383 | 0.66 | 4,4 | 99.9 % | 32.6 % | 0.0 % | 0.0 % | 0.0 % | 0.03/0.44 | 99.6 % | 0.6 % | roads |  |
| 1049 | x12_y-10 | outer | 1.382 | 0.77 | 4,4 | 98.9 % | 29.5 % | 0.0 % | 0.3 % | 0.0 % | 0.23/0.49 | 98.3 % | 0.3 % | roads |  |
| 1050 | x41_y-12 | outer | 1.382 | 0.76 | 0,-4 | 99.9 % | 15.5 % | 0.0 % | 1.7 % | 0.0 % | - | 99.6 % | 0.4 % | classes |  |
| 1051 | x-20_y-13 | outer | 1.382 | 0.74 | 4,4 | 99.5 % | 26.8 % | 0.0 % | 0.3 % | 0.0 % | 0.30/0.65 | 98.7 % | 10.9 % | roads |  |
| 1052 | x18_y-4 | river-forest | 1.382 | 0.61 | -8,-4 | 91.6 % | 37.6 % | 0.0 % | 0.1 % | 0.0 % | - | 91.3 % | 0.0 % | - |  |
| 1053 | x14_y-14 | outer | 1.381 | 0.66 | 4,4 | 99.6 % | 28.8 % | 0.0 % | 3.7 % | 0.0 % | 0.46/0.78 | 98.8 % | 16.8 % | - |  |
| 1054 | x-30_y-5 | river-forest | 1.381 | 0.57 | 0,0 | 92.8 % | 35.0 % | 0.3 % | 0.0 % | 0.0 % | - | 92.3 % | 0.0 % | - |  |
| 1055 | x9_y-14 | outer | 1.381 | 0.80 | 0,-4 | 99.3 % | 29.8 % | 0.0 % | 0.5 % | 0.0 % | 0.13/0.41 | 98.3 % | 0.3 % | roads |  |
| 1056 | x-11_y-12 | outer | 1.381 | 0.71 | 4,4 | 98.7 % | 33.5 % | 0.0 % | 0.1 % | 0.0 % | 0.15/0.52 | 98.4 % | 2.3 % | roads |  |
| 1057 | x35_y-9 | outer | 1.381 | 0.81 | 4,4 | 98.3 % | 17.6 % | 0.0 % | 0.3 % | 0.0 % | - | 98.1 % | 0.3 % | classes |  |
| 1058 | x24_y-9 | outer | 1.381 | 0.41 | 12,-4 | 98.5 % | 36.0 % | 0.0 % | 1.3 % | 0.0 % | - | 98.9 % | 0.0 % | - |  |
| 1059 | x-12_y-15 | outer | 1.379 | 0.66 | 4,4 | 97.7 % | 35.3 % | 0.0 % | 0.6 % | 0.0 % | 0.40/0.69 | 94.8 % | 4.4 % | - |  |
| 1060 | x-6_y1 | sonhos-boca | 1.379 | 0.65 | 8,4 | 93.0 % | 49.0 % | 0.0 % | 0.4 % | 0.0 % | 0.68/0.83 | 84.6 % | 1.5 % | - |  |
| 1061 | x22_y-11 | outer | 1.378 | 0.59 | 0,0 | 96.6 % | 23.1 % | 0.0 % | 0.4 % | 0.0 % | - | 96.6 % | 0.1 % | - |  |
| 1062 | x-7_y-9 | outer | 1.378 | 0.56 | 8,8 | 96.1 % | 24.0 % | 0.0 % | 0.3 % | 0.0 % | 0.26/0.72 | 93.7 % | 5.7 % | - |  |
| 1063 | x8_y-8 | outer | 1.377 | 0.74 | 4,4 | 97.6 % | 28.3 % | 0.0 % | 2.0 % | 0.0 % | 0.81/0.74 | 92.7 % | 0.4 % | - |  |
| 1064 | x-48_y-6 | outer | 1.377 | 0.61 | 4,4 | 98.7 % | 31.3 % | 0.0 % | 0.3 % | 0.0 % | 0.53/0.81 | 98.6 % | 0.0 % | - |  |
| 1065 | x11_y-13 | outer | 1.377 | 0.69 | 4,4 | 99.7 % | 31.6 % | 0.1 % | 1.8 % | 0.0 % | 0.26/0.53 | 98.5 % | 1.1 % | roads |  |
| 1066 | x32_y-12 | outer | 1.375 | 0.85 | 0,-4 | 98.0 % | 18.8 % | 0.0 % | 0.1 % | 0.0 % | - | 97.9 % | 0.2 % | classes |  |
| 1067 | x26_y-4 | outer | 1.374 | 0.60 | 0,-8 | 93.1 % | 35.6 % | 0.0 % | 0.0 % | 0.0 % | - | 90.8 % | 0.0 % | - |  |
| 1068 | x37_y-16 | outer | 1.374 | 0.80 | 0,0 | 98.0 % | 19.8 % | 0.0 % | 0.3 % | 0.0 % | - | 97.3 % | 0.1 % | classes |  |
| 1069 | x-55_y-16 | outer | 1.373 | 0.78 | 4,4 | 99.9 % | 14.6 % | 0.0 % | 0.8 % | 0.0 % | - | 99.8 % | 0.0 % | classes |  |
| 1070 | x-9_y-14 | outer | 1.373 | 0.70 | 4,4 | 97.2 % | 30.0 % | 0.0 % | 0.5 % | 0.0 % | 0.54/0.71 | 96.7 % | 2.4 % | - |  |
| 1071 | x1_y1 | centro | 1.373 | 0.69 | 4,8 | 92.2 % | 45.8 % | 0.0 % | 2.3 % | 0.0 % | 0.76/0.87 | 87.9 % | 9.8 % | - |  |
| 1072 | x7_y-5 | river-forest | 1.373 | 0.77 | 4,4 | 95.9 % | 39.1 % | 0.0 % | 2.4 % | 0.0 % | 0.84/0.94 | 89.3 % | 4.5 % | - |  |
| 1073 | x-32_y-14 | outer | 1.373 | 0.51 | 0,0 | 99.1 % | 30.8 % | 0.0 % | 1.7 % | 0.0 % | 0.47/0.72 | 98.8 % | 1.5 % | - |  |
| 1074 | x-9_y-12 | outer | 1.373 | 0.50 | 0,-4 | 96.4 % | 33.7 % | 0.0 % | 0.1 % | 0.0 % | 0.09/0.23 | 93.3 % | 0.0 % | - |  |
| 1075 | x35_y-5 | outer | 1.372 | 0.57 | 4,8 | 99.4 % | 16.5 % | 0.0 % | 1.0 % | 0.0 % | 1.00/0.59 | 99.5 % | 0.0 % | classes |  |
| 1076 | x-50_y-2 | south-strip | 1.372 | 0.77 | 4,4 | 99.2 % | 31.1 % | 0.0 % | 0.4 % | 0.0 % | 0.49/0.81 | 98.4 % | 3.5 % | - |  |
| 1077 | x40_y-3 | outer | 1.371 | 0.74 | 4,4 | 98.9 % | 27.4 % | 0.0 % | 1.9 % | 0.0 % | 0.81/0.93 | 97.0 % | 1.9 % | - |  |
| 1078 | x-12_y-11 | outer | 1.371 | 0.57 | 4,4 | 97.9 % | 33.2 % | 0.0 % | 0.0 % | 0.0 % | 0.24/0.52 | 97.7 % | 0.6 % | roads |  |
| 1079 | x-32_y-2 | inner-ring | 1.369 | 0.70 | 4,4 | 95.7 % | 39.2 % | 0.0 % | 1.0 % | 0.0 % | 0.65/0.82 | 85.8 % | 14.4 % | - |  |
| 1080 | x37_y-6 | outer | 1.369 | 0.73 | 4,4 | 100.0 % | 14.3 % | 0.0 % | 0.6 % | 0.0 % | - | 100.0 % | 0.1 % | classes |  |
| 1081 | x-27_y-17 | outer | 1.369 | 0.68 | 0,-4 | 98.0 % | 35.5 % | 0.0 % | 0.0 % | 0.0 % | 0.02/0.34 | 97.2 % | 0.6 % | roads |  |
| 1082 | x36_y-10 | outer | 1.369 | 0.79 | 0,-4 | 99.0 % | 16.5 % | 0.0 % | 0.0 % | 0.0 % | 0.11/0.76 | 98.5 % | 0.2 % | classes |  |
| 1083 | x17_y-16 | outer | 1.369 | 0.58 | 4,4 | 95.6 % | 33.1 % | 0.0 % | 5.9 % | 0.0 % | 0.56/0.70 | 92.2 % | 30.4 % | - |  |
| 1084 | x-4_y-12 | outer | 1.368 | 0.46 | 8,4 | 99.4 % | 27.8 % | 0.0 % | 2.3 % | 0.0 % | - | 99.2 % | 0.0 % | - |  |
| 1085 | x19_y-13 | outer | 1.368 | 0.53 | 4,4 | 99.2 % | 17.0 % | 0.0 % | 4.3 % | 0.0 % | 0.00/0.73 | 98.5 % | 16.0 % | classes |  |
| 1086 | x-28_y-15 | outer | 1.367 | 0.49 | 16,8 | 95.3 % | 35.3 % | 0.0 % | 1.1 % | 0.0 % | 0.65/0.76 | 96.4 % | 0.5 % | - |  |
| 1087 | x-36_y-8 | outer | 1.367 | 0.48 | -4,-4 | 95.2 % | 33.5 % | 0.1 % | 0.0 % | 0.0 % | - | 94.7 % | 0.0 % | - |  |
| 1088 | x28_y-13 | outer | 1.367 | 0.85 | 4,0 | 97.9 % | 20.7 % | 0.0 % | 0.0 % | 0.0 % | - | 96.8 % | 0.0 % | - |  |
| 1089 | x18_y-3 | inner-ring | 1.367 | 0.81 | 4,4 | 97.7 % | 28.5 % | 0.0 % | 0.6 % | 0.0 % | 0.61/0.72 | 96.2 % | 0.3 % | - |  |
| 1090 | x-37_y-6 | outer | 1.367 | 0.80 | 4,4 | 96.9 % | 34.8 % | 0.0 % | 0.3 % | 0.0 % | 0.50/0.72 | 94.3 % | 3.3 % | - |  |
| 1091 | x12_y-2 | inner-ring | 1.367 | 0.79 | 4,4 | 96.4 % | 34.5 % | 0.0 % | 0.5 % | 0.0 % | 0.83/0.93 | 91.4 % | 1.8 % | - |  |
| 1092 | x-5_y-16 | outer | 1.365 | 0.60 | 4,4 | 98.1 % | 29.5 % | 0.0 % | 3.8 % | 0.0 % | 0.62/0.66 | 97.3 % | 0.7 % | - |  |
| 1093 | x-34_y-12 | outer | 1.364 | 0.55 | 0,-8 | 98.6 % | 30.6 % | 0.0 % | 0.3 % | 0.0 % | 0.30/0.53 | 97.5 % | 0.3 % | roads |  |
| 1094 | x3_y1 | centro | 1.364 | 0.71 | 4,8 | 92.6 % | 43.9 % | 0.0 % | 5.1 % | 0.0 % | 0.83/0.91 | 94.6 % | 8.2 % | - |  |
| 1095 | x36_y-4 | outer | 1.364 | 0.58 | 4,4 | 99.3 % | 26.4 % | 0.0 % | 0.3 % | 0.0 % | 0.71/0.91 | 99.2 % | 0.3 % | - |  |
| 1096 | x29_y-14 | outer | 1.364 | 0.79 | 4,4 | 98.0 % | 22.0 % | 0.0 % | 0.1 % | 0.0 % | - | 95.9 % | 0.0 % | - |  |
| 1097 | x-57_y-3 | south-strip | 1.363 | 0.75 | 0,4 | 98.1 % | 34.2 % | 0.0 % | 1.0 % | 0.0 % | 0.62/0.89 | 96.0 % | 5.3 % | - |  |
| 1098 | x-28_y-4 | inner-ring | 1.363 | 0.65 | 4,4 | 97.5 % | 32.2 % | 0.0 % | 2.8 % | 0.0 % | 0.72/0.87 | 96.1 % | 6.9 % | - |  |
| 1099 | x31_y-10 | outer | 1.362 | 0.83 | 4,4 | 97.2 % | 21.8 % | 0.0 % | 0.3 % | 0.0 % | - | 98.1 % | 0.0 % | - |  |
| 1100 | x23_y-16 | outer | 1.362 | 0.77 | 4,4 | 99.9 % | 12.3 % | 0.0 % | 1.0 % | 0.0 % | - | 99.6 % | 8.3 % | classes |  |
| 1101 | x-21_y-9 | outer | 1.361 | 0.65 | 0,-4 | 97.2 % | 26.5 % | 0.0 % | 1.8 % | 0.0 % | - | 95.9 % | 1.3 % | - |  |
| 1102 | x-11_y-10 | outer | 1.361 | 0.73 | 4,4 | 95.8 % | 29.8 % | 0.0 % | 0.3 % | 0.0 % | 0.87/0.40 | 92.9 % | 0.3 % | - |  |
| 1103 | x25_y-8 | outer | 1.361 | 0.40 | 0,-8 | 98.5 % | 38.7 % | 0.0 % | 0.1 % | 0.0 % | - | 98.1 % | 0.0 % | - |  |
| 1104 | x39_y-13 | outer | 1.360 | 0.82 | 4,4 | 100.0 % | 23.2 % | 0.0 % | 0.1 % | 0.0 % | 0.52/0.70 | 100.0 % | 0.3 % | - |  |
| 1105 | x10_y-17 | outer | 1.360 | 0.84 | 4,4 | 96.9 % | 27.6 % | 0.0 % | 1.5 % | 0.0 % | - | 93.1 % | 5.2 % | - |  |
| 1106 | x-18_y-11 | outer | 1.359 | 0.58 | 4,4 | 99.3 % | 24.8 % | 0.0 % | 2.9 % | 0.0 % | 0.35/0.45 | 99.3 % | 4.5 % | - |  |
| 1107 | x27_y2 | inner-ring | 1.359 | 0.04 | -28,0 | 5.2 % | 11.8 % | 0.0 % | 49.2 % | 0.0 % | - | 14.1 % | 0.0 % | - |  |
| 1108 | x15_y-12 | outer | 1.359 | 0.76 | 8,4 | 99.6 % | 27.4 % | 0.0 % | 6.5 % | 0.0 % | 0.60/0.76 | 99.2 % | 19.0 % | - |  |
| 1109 | x0_y-4 | river-forest | 1.359 | 0.68 | 0,0 | 98.7 % | 18.6 % | 0.0 % | 0.1 % | 0.0 % | 0.76/0.55 | 98.4 % | 0.0 % | classes |  |
| 1110 | x34_y-9 | outer | 1.358 | 0.79 | 4,4 | 98.6 % | 18.2 % | 0.0 % | 0.0 % | 0.0 % | - | 98.8 % | 0.0 % | classes |  |
| 1111 | x-22_y-13 | outer | 1.358 | 0.59 | 8,4 | 98.4 % | 31.0 % | 0.0 % | 1.0 % | 0.0 % | 0.45/0.68 | 98.5 % | 2.6 % | - |  |
| 1112 | x-30_y-16 | outer | 1.358 | 0.56 | 8,4 | 97.6 % | 34.1 % | 0.1 % | 0.3 % | 0.0 % | 0.45/0.67 | 96.6 % | 0.5 % | - |  |
| 1113 | x39_y-8 | outer | 1.358 | 0.82 | 0,-4 | 99.4 % | 20.7 % | 0.0 % | 2.2 % | 0.0 % | - | 99.0 % | 0.1 % | - |  |
| 1114 | x-14_y-15 | outer | 1.358 | 0.61 | 4,4 | 99.1 % | 35.7 % | 0.0 % | 3.1 % | 0.0 % | 0.22/0.55 | 98.4 % | 8.4 % | roads |  |
| 1115 | x30_y-3 | river-forest | 1.358 | 0.69 | 4,4 | 99.1 % | 35.4 % | 0.0 % | 0.5 % | 0.0 % | 0.49/0.83 | 97.4 % | 2.1 % | - |  |
| 1116 | x9_y-10 | outer | 1.358 | 0.79 | 4,4 | 99.5 % | 30.1 % | 0.0 % | 0.1 % | 0.0 % | 0.44/0.72 | 98.1 % | 2.1 % | - |  |
| 1117 | x-38_y-6 | outer | 1.357 | 0.62 | 4,8 | 97.8 % | 34.5 % | 0.0 % | 0.5 % | 0.0 % | 0.40/0.65 | 97.0 % | 1.0 % | - |  |
| 1118 | x-15_y-16 | outer | 1.356 | 0.62 | 4,4 | 94.9 % | 35.7 % | 0.0 % | 0.4 % | 0.0 % | 0.43/0.58 | 92.0 % | 10.4 % | - |  |
| 1119 | x29_y0 | inner-ring | 1.356 | 0.68 | 4,4 | 94.2 % | 48.2 % | 0.0 % | 0.4 % | 0.0 % | 0.61/0.80 | 83.2 % | 9.3 % | - |  |
| 1120 | x33_y-10 | outer | 1.356 | 0.70 | 4,4 | 98.1 % | 20.2 % | 0.0 % | 0.1 % | 0.0 % | 0.23/0.81 | 98.1 % | 0.4 % | - |  |
| 1121 | x41_y-3 | outer | 1.355 | 0.82 | 4,4 | 99.7 % | 31.2 % | 0.0 % | 0.4 % | 0.0 % | 0.62/0.93 | 98.9 % | 2.6 % | - |  |
| 1122 | x5_y-11 | outer | 1.355 | 0.74 | 4,4 | 99.3 % | 29.7 % | 0.0 % | 2.0 % | 0.0 % | 0.61/0.83 | 98.1 % | 7.2 % | - |  |
| 1123 | x-6_y-16 | outer | 1.354 | 0.68 | 4,4 | 99.3 % | 28.4 % | 0.0 % | 0.5 % | 0.0 % | 0.40/0.61 | 98.5 % | 1.6 % | - |  |
| 1124 | x26_y-16 | outer | 1.354 | 0.68 | 0,-4 | 98.6 % | 21.9 % | 0.0 % | 1.3 % | 0.0 % | 0.68/0.53 | 98.0 % | 0.1 % | - |  |
| 1125 | x17_y-6 | river-forest | 1.354 | 0.86 | 0,-4 | 92.9 % | 37.2 % | 0.0 % | 0.0 % | 0.0 % | - | 91.6 % | 0.0 % | - |  |
| 1126 | x-31_y-12 | outer | 1.354 | 0.70 | 4,4 | 96.7 % | 34.4 % | 0.0 % | 0.5 % | 0.0 % | 0.54/0.74 | 96.1 % | 3.2 % | - |  |
| 1127 | x-15_y-15 | outer | 1.354 | 0.61 | 4,8 | 97.9 % | 36.2 % | 0.0 % | 1.5 % | 0.0 % | 0.29/0.63 | 94.6 % | 16.0 % | roads |  |
| 1128 | x-35_y-16 | outer | 1.353 | 0.48 | 0,-4 | 99.9 % | 34.2 % | 0.0 % | 0.9 % | 0.0 % | 0.26/0.53 | 99.8 % | 1.0 % | roads |  |
| 1129 | x-5_y-17 | outer | 1.353 | 0.62 | 4,4 | 98.6 % | 27.6 % | 0.0 % | 1.5 % | 0.0 % | 0.34/0.43 | 97.0 % | 0.9 % | - |  |
| 1130 | x-5_y-5 | river-forest | 1.353 | 0.69 | 0,-4 | 99.9 % | 15.4 % | 0.0 % | 0.0 % | 0.0 % | - | 99.5 % | 0.0 % | classes |  |
| 1131 | x41_y-11 | outer | 1.353 | 0.77 | 4,4 | 99.2 % | 25.2 % | 0.0 % | 0.5 % | 0.0 % | 0.66/0.79 | 98.2 % | 0.9 % | - |  |
| 1132 | x7_y-16 | outer | 1.353 | 0.50 | 4,4 | 95.9 % | 36.7 % | 0.0 % | 4.1 % | 0.0 % | - | 92.4 % | 4.8 % | orientation |  |
| 1133 | x24_y-10 | outer | 1.352 | 0.70 | 0,-4 | 95.4 % | 29.9 % | 0.0 % | 0.5 % | 0.0 % | - | 95.1 % | 0.0 % | - |  |
| 1134 | x21_y-11 | outer | 1.352 | 0.78 | 4,4 | 98.3 % | 19.6 % | 0.0 % | 0.0 % | 0.0 % | - | 98.6 % | 0.0 % | classes |  |
| 1135 | x27_y-16 | outer | 1.352 | 0.61 | 4,0 | 98.3 % | 21.6 % | 0.0 % | 1.1 % | 0.0 % | 0.31/0.39 | 98.9 % | 0.0 % | - |  |
| 1136 | x26_y-17 | outer | 1.352 | 0.77 | 4,4 | 98.9 % | 17.7 % | 0.0 % | 0.1 % | 0.0 % | - | 97.2 % | 4.8 % | classes |  |
| 1137 | x10_y-4 | inner-ring | 1.351 | 0.77 | 4,4 | 97.2 % | 34.0 % | 0.0 % | 0.6 % | 0.0 % | 0.46/0.70 | 95.0 % | 9.6 % | - |  |
| 1138 | x-1_y-14 | outer | 1.350 | 0.66 | 8,4 | 97.4 % | 31.5 % | 0.0 % | 0.5 % | 0.0 % | 0.38/0.53 | 96.5 % | 1.0 % | - |  |
| 1139 | x-45_y-14 | outer | 1.350 | 0.67 | 4,4 | 98.6 % | 34.4 % | 0.0 % | 0.3 % | 0.0 % | 0.28/0.54 | 95.9 % | 2.2 % | roads |  |
| 1140 | x-22_y-17 | outer | 1.350 | 0.71 | 4,4 | 97.9 % | 32.6 % | 0.0 % | 1.3 % | 0.0 % | 0.32/0.49 | 96.6 % | 2.9 % | - |  |
| 1141 | x-5_y-12 | outer | 1.349 | 0.45 | 8,8 | 99.4 % | 28.7 % | 0.0 % | 0.5 % | 0.0 % | - | 99.4 % | 0.0 % | - |  |
| 1142 | x-2_y-17 | outer | 1.349 | 0.61 | 0,4 | 100.0 % | 29.3 % | 0.0 % | 1.4 % | 0.0 % | 0.27/0.51 | 100.0 % | 1.3 % | roads |  |
| 1143 | x4_y-9 | river-forest | 1.349 | 0.59 | 0,-4 | 90.6 % | 31.5 % | 0.0 % | 1.4 % | 0.0 % | 0.10/0.54 | 89.2 % | 32.1 % | - |  |
| 1144 | x-41_y-5 | river-forest | 1.348 | 0.73 | 4,4 | 96.0 % | 35.2 % | 0.0 % | 0.9 % | 0.0 % | 0.61/0.72 | 92.2 % | 5.5 % | - |  |
| 1145 | x-31_y-5 | river-forest | 1.348 | 0.69 | 4,4 | 95.0 % | 32.6 % | 0.0 % | 0.1 % | 0.0 % | 0.85/0.92 | 92.1 % | 8.5 % | - |  |
| 1146 | x34_y-12 | outer | 1.348 | 0.76 | 4,4 | 98.5 % | 22.4 % | 0.0 % | 0.4 % | 0.0 % | - | 96.6 % | 0.0 % | - |  |
| 1147 | x37_y-11 | outer | 1.348 | 0.75 | 4,4 | 98.6 % | 20.3 % | 0.0 % | 0.1 % | 0.0 % | - | 98.0 % | 0.0 % | - |  |
| 1148 | x-41_y-2 | inner-ring | 1.347 | 0.74 | 0,4 | 97.9 % | 29.0 % | 0.0 % | 2.3 % | 0.0 % | 0.65/0.84 | 96.3 % | 16.6 % | - |  |
| 1149 | x33_y-9 | outer | 1.347 | 0.85 | 4,4 | 99.0 % | 18.0 % | 0.0 % | 0.0 % | 0.0 % | - | 99.3 % | 0.0 % | classes |  |
| 1150 | x-39_y-14 | outer | 1.346 | 0.40 | 8,4 | 99.3 % | 38.6 % | 0.0 % | 0.1 % | 0.0 % | - | 99.4 % | 0.1 % | - |  |
| 1151 | x35_y-6 | outer | 1.346 | 0.79 | 4,4 | 96.9 % | 27.2 % | 0.0 % | 1.3 % | 0.0 % | 0.64/0.74 | 96.5 % | 1.0 % | - |  |
| 1152 | x31_y-9 | outer | 1.345 | 0.87 | 0,-4 | 98.1 % | 22.3 % | 0.0 % | 0.8 % | 0.0 % | - | 98.5 % | 0.0 % | - |  |
| 1153 | x-11_y-5 | inner-ring | 1.345 | 0.81 | 4,4 | 96.4 % | 40.1 % | 0.0 % | 1.9 % | 0.0 % | 0.75/0.84 | 88.9 % | 3.7 % | - |  |
| 1154 | x0_y-3 | inner-ring | 1.345 | 0.48 | -4,-8 | 98.7 % | 22.3 % | 0.0 % | 0.1 % | 0.0 % | 0.82/0.71 | 99.2 % | 0.1 % | - |  |
| 1155 | x13_y-17 | outer | 1.344 | 0.70 | 4,4 | 99.9 % | 29.9 % | 0.0 % | 2.3 % | 0.0 % | 0.36/0.70 | 99.8 % | 15.5 % | - |  |
| 1156 | x34_y-3 | river-forest | 1.344 | 0.73 | 4,4 | 97.6 % | 38.1 % | 0.0 % | 0.0 % | 0.0 % | 0.48/0.71 | 93.7 % | 0.5 % | - |  |
| 1157 | x-14_y-13 | outer | 1.343 | 0.74 | 4,4 | 99.7 % | 29.0 % | 0.0 % | 1.8 % | 0.0 % | 0.42/0.69 | 99.3 % | 10.8 % | - |  |
| 1158 | x-43_y-5 | river-forest | 1.343 | 0.80 | 4,4 | 98.5 % | 29.9 % | 0.0 % | 1.5 % | 0.0 % | 0.67/0.87 | 97.9 % | 7.5 % | - |  |
| 1159 | x21_y-9 | outer | 1.342 | 0.47 | 0,-8 | 95.2 % | 36.7 % | 0.1 % | 0.0 % | 0.0 % | - | 95.0 % | 0.0 % | - |  |
| 1160 | x-1_y-6 | river-forest | 1.342 | 0.80 | 0,0 | 96.2 % | 27.8 % | 0.0 % | 0.0 % | 0.0 % | - | 95.6 % | 0.0 % | - |  |
| 1161 | x8_y-12 | outer | 1.342 | 0.53 | 4,8 | 98.9 % | 21.5 % | 0.0 % | 1.1 % | 0.0 % | - | 98.8 % | 0.0 % | - |  |
| 1162 | x-44_y-13 | outer | 1.342 | 0.64 | 4,4 | 97.1 % | 32.8 % | 0.1 % | 0.3 % | 0.0 % | 0.42/0.55 | 96.1 % | 0.3 % | - |  |
| 1163 | x-48_y-8 | outer | 1.342 | 0.59 | 8,4 | 96.2 % | 29.4 % | 0.0 % | 1.0 % | 0.0 % | - | 96.0 % | 0.1 % | - |  |
| 1164 | x-17_y-2 | inner-ring | 1.342 | 0.76 | 4,4 | 96.9 % | 35.3 % | 0.0 % | 1.5 % | 0.0 % | 0.77/0.87 | 91.8 % | 5.3 % | - |  |
| 1165 | x-57_y1 | south-strip | 1.342 | 0.82 | 4,4 | 94.7 % | 42.0 % | 0.0 % | 1.5 % | 0.0 % | 0.56/0.84 | 87.5 % | 28.5 % | - |  |
| 1166 | x1_y-5 | inner-ring | 1.342 | 0.74 | -4,-4 | 97.9 % | 22.8 % | 0.0 % | 0.1 % | 0.0 % | 0.18/0.35 | 97.5 % | 0.0 % | - |  |
| 1167 | x-44_y-6 | outer | 1.341 | 0.69 | 4,4 | 99.0 % | 30.1 % | 0.0 % | 1.0 % | 0.0 % | 0.33/0.52 | 98.5 % | 1.5 % | - |  |
| 1168 | x29_y-9 | outer | 1.341 | 0.76 | 4,4 | 98.0 % | 23.8 % | 0.0 % | 1.0 % | 0.0 % | - | 98.1 % | 0.0 % | - |  |
| 1169 | x-41_y-7 | outer | 1.341 | 0.69 | 4,4 | 99.5 % | 32.1 % | 0.0 % | 0.6 % | 0.0 % | 0.32/0.58 | 98.8 % | 1.5 % | roads |  |
| 1170 | x32_y-14 | outer | 1.341 | 0.63 | 4,0 | 99.9 % | 18.1 % | 0.0 % | 0.9 % | 0.0 % | - | 99.7 % | 0.2 % | classes |  |
| 1171 | x7_y-7 | outer | 1.341 | 0.78 | 4,4 | 97.7 % | 28.1 % | 0.0 % | 1.4 % | 0.0 % | 0.92/0.92 | 95.0 % | 0.5 % | - |  |
| 1172 | x31_y-13 | outer | 1.340 | 0.54 | 8,0 | 99.9 % | 20.3 % | 0.0 % | 1.9 % | 0.0 % | - | 99.7 % | 0.0 % | - |  |
| 1173 | x-45_y-13 | outer | 1.340 | 0.50 | 4,8 | 98.9 % | 33.0 % | 0.1 % | 0.8 % | 0.0 % | 0.33/0.62 | 99.3 % | 5.1 % | roads |  |
| 1174 | x22_y-5 | outer | 1.340 | 0.69 | 4,4 | 95.2 % | 33.3 % | 0.0 % | 0.0 % | 0.0 % | - | 92.3 % | 0.0 % | - |  |
| 1175 | x-50_y0 | south-strip | 1.339 | 0.75 | 4,4 | 96.0 % | 38.8 % | 0.0 % | 1.1 % | 0.0 % | 0.89/0.96 | 90.4 % | 1.3 % | - |  |
| 1176 | x-44_y-17 | outer | 1.339 | 0.63 | 4,0 | 99.9 % | 20.2 % | 0.0 % | 1.9 % | 0.0 % | - | 99.9 % | 0.0 % | - |  |
| 1177 | x30_y-14 | outer | 1.339 | 0.78 | 4,4 | 98.1 % | 23.6 % | 0.0 % | 0.1 % | 0.0 % | - | 96.5 % | 0.1 % | - |  |
| 1178 | x32_y-9 | outer | 1.338 | 0.82 | 4,4 | 98.8 % | 19.6 % | 0.0 % | 0.0 % | 0.0 % | - | 99.0 % | 0.0 % | classes |  |
| 1179 | x17_y-5 | river-forest | 1.336 | 0.65 | 4,4 | 93.7 % | 36.3 % | 0.0 % | 0.0 % | 0.0 % | - | 92.7 % | 0.0 % | - |  |
| 1180 | x33_y-15 | outer | 1.336 | 0.64 | 0,0 | 98.0 % | 23.3 % | 0.0 % | 0.0 % | 0.0 % | - | 97.1 % | 0.0 % | - |  |
| 1181 | x6_y-12 | outer | 1.336 | 0.69 | 0,-4 | 97.1 % | 25.5 % | 0.0 % | 0.0 % | 0.0 % | - | 96.1 % | 1.2 % | - |  |
| 1182 | x-20_y-14 | outer | 1.335 | 0.75 | 4,4 | 97.9 % | 33.3 % | 0.0 % | 3.3 % | 0.0 % | 0.56/0.71 | 95.9 % | 11.1 % | - |  |
| 1183 | x-54_y-2 | south-strip | 1.335 | 0.74 | 4,4 | 99.7 % | 33.9 % | 0.0 % | 0.3 % | 0.0 % | 0.48/0.84 | 99.6 % | 4.8 % | - |  |
| 1184 | x-47_y-9 | outer | 1.335 | 0.54 | 4,0 | 97.8 % | 33.0 % | 0.0 % | 0.4 % | 0.0 % | 0.33/0.51 | 97.2 % | 0.6 % | - |  |
| 1185 | x-16_y-14 | outer | 1.335 | 0.82 | 4,4 | 99.9 % | 31.5 % | 0.0 % | 1.1 % | 0.0 % | 0.48/0.77 | 100.0 % | 3.4 % | - |  |
| 1186 | x-55_y-2 | south-strip | 1.335 | 0.69 | 4,4 | 98.3 % | 38.2 % | 0.0 % | 0.9 % | 0.0 % | 0.53/0.86 | 98.1 % | 4.3 % | - |  |
| 1187 | x39_y-1 | inner-ring | 1.334 | 0.74 | 4,4 | 97.0 % | 37.3 % | 0.0 % | 2.0 % | 0.0 % | 0.83/0.93 | 93.9 % | 1.0 % | - |  |
| 1188 | x32_y-10 | outer | 1.334 | 0.81 | 4,4 | 97.9 % | 22.5 % | 0.0 % | 0.3 % | 0.0 % | - | 98.7 % | 0.2 % | - |  |
| 1189 | x34_y-8 | outer | 1.334 | 0.83 | 4,4 | 99.5 % | 17.9 % | 0.0 % | 0.0 % | 0.0 % | - | 99.7 % | 0.0 % | classes |  |
| 1190 | x40_y-9 | outer | 1.333 | 0.64 | 4,4 | 99.5 % | 20.0 % | 0.0 % | 0.8 % | 0.0 % | - | 99.2 % | 0.0 % | - |  |
| 1191 | x-48_y-7 | outer | 1.333 | 0.56 | 4,4 | 98.2 % | 22.4 % | 0.0 % | 0.3 % | 0.0 % | - | 98.4 % | 0.0 % | - |  |
| 1192 | x-32_y-12 | outer | 1.333 | 0.74 | 4,4 | 97.5 % | 35.0 % | 0.0 % | 0.0 % | 0.0 % | 0.34/0.61 | 95.3 % | 9.1 % | roads |  |
| 1193 | x9_y-9 | outer | 1.332 | 0.82 | 4,4 | 99.7 % | 29.3 % | 0.0 % | 0.8 % | 0.0 % | 0.59/0.81 | 98.7 % | 4.6 % | - |  |
| 1194 | x-12_y-8 | inner-ring | 1.332 | 0.73 | 4,4 | 96.5 % | 39.1 % | 0.0 % | 1.1 % | 0.0 % | 0.54/0.75 | 93.1 % | 9.0 % | - |  |
| 1195 | x-41_y-6 | outer | 1.332 | 0.70 | 8,4 | 97.8 % | 35.2 % | 0.0 % | 1.0 % | 0.0 % | 0.43/0.61 | 96.2 % | 2.0 % | - |  |
| 1196 | x-4_y-1 | sonhos-boca | 1.331 | 0.67 | 8,8 | 27.1 % | 44.4 % | 0.0 % | 1.1 % | 0.0 % | - | 16.1 % | 1.5 % | - |  |
| 1197 | x35_y-8 | outer | 1.331 | 0.60 | 4,0 | 99.3 % | 19.6 % | 0.0 % | 0.1 % | 0.0 % | - | 99.0 % | 0.0 % | classes |  |
| 1198 | x36_y-16 | outer | 1.330 | 0.79 | 0,-4 | 99.7 % | 19.8 % | 0.0 % | 1.0 % | 0.0 % | - | 99.8 % | 0.0 % | classes |  |
| 1199 | x32_y-4 | outer | 1.330 | 0.71 | 0,-8 | 98.3 % | 27.9 % | 0.0 % | 0.1 % | 0.0 % | 0.72/0.81 | 97.2 % | 0.1 % | - |  |
| 1200 | x2_y1 | centro | 1.330 | 0.72 | 4,8 | 91.9 % | 47.5 % | 0.0 % | 2.4 % | 0.0 % | 0.83/0.91 | 90.6 % | 8.3 % | - |  |
| 1201 | x-11_y-14 | outer | 1.330 | 0.67 | 4,4 | 99.6 % | 32.2 % | 0.0 % | 1.9 % | 0.0 % | 0.44/0.73 | 99.4 % | 9.8 % | - |  |
| 1202 | x-20_y-8 | outer | 1.329 | 0.76 | 4,4 | 98.9 % | 30.7 % | 0.0 % | 0.3 % | 0.0 % | 0.33/0.68 | 98.7 % | 15.7 % | roads |  |
| 1203 | x-48_y-2 | south-strip | 1.329 | 0.70 | 4,4 | 99.6 % | 31.3 % | 0.0 % | 1.4 % | 0.0 % | 0.60/0.87 | 99.6 % | 6.8 % | - |  |
| 1204 | x9_y-17 | outer | 1.329 | 0.63 | 4,4 | 98.8 % | 29.9 % | 0.0 % | 6.4 % | 0.0 % | - | 96.8 % | 11.2 % | - |  |
| 1205 | x2_y-5 | inner-ring | 1.328 | 0.55 | -4,-8 | 99.1 % | 21.0 % | 0.0 % | 0.3 % | 0.0 % | - | 98.5 % | 0.0 % | - |  |
| 1206 | x-4_y-2 | sonhos-boca | 1.328 | 0.71 | 0,-4 | 99.2 % | 23.7 % | 0.0 % | 0.4 % | 0.0 % | 0.79/0.86 | 99.1 % | 0.7 % | - |  |
| 1207 | x-5_y-4 | river-forest | 1.328 | 0.81 | -4,-4 | 98.4 % | 23.0 % | 0.0 % | 0.0 % | 0.0 % | - | 97.4 % | 0.0 % | - |  |
| 1208 | x35_y-13 | outer | 1.328 | 0.85 | 4,4 | 97.7 % | 24.8 % | 0.0 % | 0.0 % | 0.0 % | - | 97.0 % | 0.0 % | - |  |
| 1209 | x-6_y-5 | river-forest | 1.327 | 0.74 | 0,-4 | 98.6 % | 21.5 % | 0.0 % | 0.0 % | 0.0 % | - | 98.6 % | 0.0 % | - |  |
| 1210 | x15_y-4 | inner-ring | 1.327 | 0.77 | 4,4 | 94.2 % | 49.8 % | 0.0 % | 0.0 % | 0.0 % | 0.71/0.78 | 82.4 % | 0.1 % | - |  |
| 1211 | x2_y-11 | river-forest | 1.327 | 0.65 | 0,-4 | 97.4 % | 25.8 % | 0.0 % | 0.0 % | 0.0 % | - | 96.7 % | 0.0 % | - |  |
| 1212 | x-37_y-5 | river-forest | 1.326 | 0.64 | 4,4 | 97.8 % | 34.0 % | 0.0 % | 0.6 % | 0.0 % | 0.56/0.75 | 95.7 % | 5.3 % | - |  |
| 1213 | x35_y-17 | outer | 1.326 | 0.81 | 4,4 | 100.0 % | 19.7 % | 0.0 % | 1.1 % | 0.0 % | - | 100.0 % | 0.0 % | classes |  |
| 1214 | x-43_y-4 | south-strip | 1.326 | 0.83 | 4,4 | 98.3 % | 35.5 % | 0.0 % | 0.8 % | 0.0 % | 0.53/0.79 | 94.8 % | 10.6 % | - |  |
| 1215 | x30_y-9 | outer | 1.326 | 0.85 | 4,4 | 97.8 % | 26.3 % | 0.0 % | 1.3 % | 0.0 % | - | 98.1 % | 0.0 % | - |  |
| 1216 | x0_y-13 | river-forest | 1.325 | 0.67 | 0,0 | 95.8 % | 34.2 % | 0.0 % | 0.8 % | 0.0 % | 0.54/0.69 | 91.6 % | 3.2 % | - |  |
| 1217 | x27_y-17 | outer | 1.325 | 0.69 | 8,4 | 99.5 % | 21.8 % | 0.0 % | 1.0 % | 0.0 % | - | 98.7 % | 0.0 % | - |  |
| 1218 | x-44_y-15 | outer | 1.325 | 0.50 | 4,4 | 98.8 % | 21.9 % | 0.0 % | 0.3 % | 0.0 % | 0.19/0.67 | 98.5 % | 0.0 % | - |  |
| 1219 | x38_y-15 | outer | 1.325 | 0.85 | 4,4 | 99.5 % | 19.9 % | 0.0 % | 0.3 % | 0.0 % | - | 99.1 % | 0.0 % | classes |  |
| 1220 | x32_y-15 | outer | 1.325 | 0.81 | 0,-4 | 99.0 % | 20.6 % | 0.0 % | 0.1 % | 0.0 % | - | 99.0 % | 0.3 % | - |  |
| 1221 | x-35_y-5 | river-forest | 1.325 | 0.70 | 4,4 | 93.8 % | 36.1 % | 0.0 % | 0.0 % | 0.0 % | 0.66/0.69 | 93.2 % | 1.2 % | - |  |
| 1222 | x37_y-4 | outer | 1.325 | 0.73 | 8,8 | 98.9 % | 28.4 % | 0.0 % | 1.1 % | 0.0 % | 0.84/0.91 | 96.5 % | 1.3 % | - |  |
| 1223 | x29_y-10 | outer | 1.325 | 0.78 | 4,4 | 99.3 % | 20.7 % | 0.0 % | 0.5 % | 0.0 % | - | 99.1 % | 0.3 % | - |  |
| 1224 | x-33_y-1 | inner-ring | 1.325 | 0.76 | 4,4 | 95.8 % | 38.2 % | 0.0 % | 0.4 % | 0.0 % | 0.69/0.82 | 92.3 % | 6.3 % | - |  |
| 1225 | x-33_y-2 | inner-ring | 1.324 | 0.72 | 4,4 | 98.1 % | 34.5 % | 0.0 % | 3.6 % | 0.0 % | 0.74/0.90 | 98.7 % | 6.1 % | - |  |
| 1226 | x8_y-9 | outer | 1.324 | 0.73 | 4,4 | 99.1 % | 21.5 % | 0.0 % | 1.0 % | 0.0 % | 0.39/0.69 | 99.2 % | 1.5 % | - |  |
| 1227 | x24_y-1 | inner-ring | 1.324 | 0.78 | 4,4 | 95.9 % | 43.8 % | 0.0 % | 2.8 % | 0.0 % | 0.80/0.92 | 93.5 % | 0.9 % | - |  |
| 1228 | x-42_y-9 | outer | 1.324 | 0.64 | 4,4 | 97.8 % | 31.9 % | 0.0 % | 1.3 % | 0.0 % | 0.50/0.64 | 97.0 % | 5.0 % | - |  |
| 1229 | x38_y-6 | outer | 1.324 | 0.76 | 0,0 | 98.8 % | 22.6 % | 0.0 % | 0.4 % | 0.0 % | - | 98.2 % | 0.0 % | - |  |
| 1230 | x32_y-16 | outer | 1.323 | 0.61 | 4,0 | 98.5 % | 22.6 % | 0.0 % | 0.3 % | 0.0 % | - | 98.6 % | 0.0 % | - |  |
| 1231 | x-31_y-2 | inner-ring | 1.321 | 0.58 | 4,4 | 96.2 % | 43.4 % | 0.0 % | 1.0 % | 0.0 % | 0.56/0.84 | 90.0 % | 16.4 % | - |  |
| 1232 | x20_y-3 | inner-ring | 1.321 | 0.85 | 0,4 | 97.5 % | 38.5 % | 0.0 % | 0.9 % | 0.0 % | 0.72/0.89 | 93.8 % | 1.2 % | - |  |
| 1233 | x23_y-3 | river-forest | 1.321 | 0.70 | 4,4 | 96.0 % | 30.4 % | 0.0 % | 0.0 % | 0.0 % | - | 95.5 % | 0.0 % | - |  |
| 1234 | x14_y-16 | outer | 1.321 | 0.53 | 8,8 | 99.9 % | 36.5 % | 0.0 % | 8.9 % | 0.0 % | 0.37/0.75 | 100.0 % | 37.0 % | - |  |
| 1235 | x-53_y-2 | south-strip | 1.320 | 0.72 | 4,4 | 99.3 % | 36.1 % | 0.0 % | 0.1 % | 0.0 % | 0.49/0.82 | 98.1 % | 4.3 % | - |  |
| 1236 | x-27_y-16 | outer | 1.319 | 0.69 | 4,4 | 97.5 % | 35.2 % | 0.0 % | 0.0 % | 0.0 % | 0.43/0.61 | 96.5 % | 0.9 % | - |  |
| 1237 | x34_y-7 | outer | 1.319 | 0.79 | 0,-4 | 97.7 % | 24.9 % | 0.0 % | 0.0 % | 0.0 % | - | 97.8 % | 0.0 % | - |  |
| 1238 | x-15_y-13 | outer | 1.318 | 0.56 | 8,8 | 98.8 % | 31.3 % | 0.0 % | 0.9 % | 0.0 % | 0.58/0.76 | 99.1 % | 2.5 % | - |  |
| 1239 | x-14_y-17 | outer | 1.318 | 0.78 | 4,4 | 98.0 % | 34.5 % | 0.0 % | 0.5 % | 0.0 % | 0.17/0.37 | 96.3 % | 5.6 % | roads |  |
| 1240 | x-4_y-9 | outer | 1.318 | 0.56 | 4,4 | 98.9 % | 22.2 % | 0.0 % | 0.1 % | 0.0 % | - | 98.5 % | 0.0 % | - |  |
| 1241 | x30_y-10 | outer | 1.318 | 0.75 | 0,-4 | 99.1 % | 20.8 % | 0.0 % | 0.1 % | 0.0 % | - | 99.2 % | 0.6 % | - |  |
| 1242 | x-11_y-11 | outer | 1.317 | 0.67 | 0,0 | 95.7 % | 33.0 % | 0.0 % | 0.0 % | 0.0 % | 0.29/0.03 | 93.8 % | 0.1 % | - |  |
| 1243 | x-43_y-6 | outer | 1.317 | 0.76 | 4,4 | 98.4 % | 31.4 % | 0.0 % | 0.4 % | 0.0 % | 0.58/0.72 | 98.0 % | 0.5 % | - |  |
| 1244 | x-40_y-4 | inner-ring | 1.317 | 0.77 | 0,-4 | 97.6 % | 36.0 % | 0.0 % | 1.1 % | 0.0 % | 0.48/0.68 | 95.1 % | 8.4 % | - |  |
| 1245 | x-33_y-11 | outer | 1.316 | 0.52 | 4,4 | 95.9 % | 39.1 % | 0.0 % | 0.1 % | 0.0 % | 0.57/0.73 | 94.4 % | 2.3 % | - |  |
| 1246 | x-28_y-13 | outer | 1.316 | 0.38 | 0,-4 | 99.9 % | 41.9 % | 0.0 % | 0.0 % | 0.0 % | - | 99.9 % | 0.0 % | - |  |
| 1247 | x-48_y2 | south-strip | 1.316 | 0.69 | 4,4 | 97.7 % | 34.8 % | 0.0 % | 1.9 % | 0.0 % | 0.72/0.95 | 95.5 % | 16.0 % | - |  |
| 1248 | x-12_y2 | inner-ring | 1.316 | 0.64 | 4,4 | 85.7 % | 49.4 % | 0.0 % | 5.5 % | 0.0 % | 0.70/0.81 | 91.8 % | 44.7 % | - |  |
| 1249 | x-35_y1 | inner-ring | 1.315 | 0.68 | 8,4 | 97.5 % | 41.0 % | 0.0 % | 4.2 % | 0.0 % | 0.57/0.79 | 95.2 % | 12.9 % | - |  |
| 1250 | x-29_y-15 | outer | 1.315 | 0.66 | 0,-4 | 98.1 % | 34.8 % | 0.0 % | 0.1 % | 0.0 % | 0.38/0.58 | 97.7 % | 0.3 % | - |  |
| 1251 | x-14_y-16 | outer | 1.315 | 0.74 | 4,4 | 99.5 % | 33.9 % | 0.0 % | 0.5 % | 0.0 % | 0.31/0.61 | 98.7 % | 6.1 % | roads |  |
| 1252 | x-39_y-5 | river-forest | 1.315 | 0.61 | 8,4 | 96.2 % | 37.7 % | 0.0 % | 1.1 % | 0.0 % | 0.54/0.65 | 93.7 % | 5.2 % | - |  |
| 1253 | x-4_y-10 | outer | 1.314 | 0.50 | 8,8 | 98.8 % | 22.9 % | 0.0 % | 0.0 % | 0.0 % | - | 98.1 % | 0.0 % | - |  |
| 1254 | x-42_y-10 | outer | 1.314 | 0.78 | 0,-4 | 99.6 % | 31.6 % | 0.0 % | 0.0 % | 0.0 % | 0.39/0.65 | 99.7 % | 2.1 % | - |  |
| 1255 | x-45_y-6 | outer | 1.314 | 0.62 | 4,4 | 97.1 % | 31.3 % | 0.0 % | 1.7 % | 0.0 % | 0.61/0.57 | 95.4 % | 2.1 % | - |  |
| 1256 | x26_y-15 | outer | 1.314 | 0.73 | 4,4 | 99.3 % | 20.7 % | 0.0 % | 0.1 % | 0.0 % | - | 99.6 % | 0.0 % | - |  |
| 1257 | x41_y-8 | outer | 1.314 | 0.72 | 0,-4 | 99.5 % | 20.7 % | 0.0 % | 0.1 % | 0.0 % | - | 99.2 % | 0.0 % | - |  |
| 1258 | x1_y-4 | inner-ring | 1.313 | 0.75 | 0,-4 | 99.9 % | 19.1 % | 0.0 % | 0.0 % | 0.0 % | 0.67/0.67 | 100.0 % | 0.0 % | classes |  |
| 1259 | x-34_y-4 | inner-ring | 1.312 | 0.66 | 4,4 | 96.5 % | 38.9 % | 0.0 % | 1.9 % | 0.0 % | 0.76/0.87 | 93.3 % | 6.0 % | - |  |
| 1260 | x-9_y-3 | sonhos-boca | 1.312 | 0.65 | 8,4 | 97.6 % | 30.2 % | 0.0 % | 0.3 % | 0.0 % | 0.88/0.94 | 96.7 % | 0.6 % | - |  |
| 1261 | x-56_y-3 | south-strip | 1.312 | 0.73 | 0,4 | 99.0 % | 39.2 % | 0.0 % | 1.4 % | 0.0 % | 0.60/0.93 | 98.2 % | 5.6 % | - |  |
| 1262 | x16_y-6 | river-forest | 1.312 | 0.78 | 0,0 | 95.3 % | 34.0 % | 0.0 % | 0.0 % | 0.0 % | - | 94.2 % | 0.0 % | - |  |
| 1263 | x32_y-13 | outer | 1.311 | 0.84 | 4,4 | 99.9 % | 19.5 % | 0.0 % | 0.1 % | 0.0 % | - | 99.8 % | 0.2 % | classes |  |
| 1264 | x35_y-14 | outer | 1.311 | 0.79 | 4,4 | 98.5 % | 24.1 % | 0.0 % | 0.1 % | 0.0 % | - | 98.1 % | 0.0 % | - |  |
| 1265 | x-40_y-9 | outer | 1.310 | 0.71 | 0,-4 | 95.8 % | 31.8 % | 0.0 % | 0.0 % | 0.0 % | - | 95.5 % | 0.2 % | - |  |
| 1266 | x35_y-15 | outer | 1.310 | 0.81 | 4,4 | 99.3 % | 22.1 % | 0.0 % | 0.0 % | 0.0 % | - | 98.3 % | 0.0 % | - |  |
| 1267 | x-31_y-14 | outer | 1.310 | 0.75 | 4,4 | 99.2 % | 33.7 % | 0.0 % | 0.0 % | 0.0 % | 0.39/0.64 | 99.1 % | 0.8 % | - |  |
| 1268 | x-47_y-8 | outer | 1.309 | 0.61 | 4,4 | 96.0 % | 33.5 % | 0.0 % | 0.6 % | 0.0 % | 0.44/0.35 | 94.5 % | 0.7 % | - |  |
| 1269 | x11_y-9 | outer | 1.309 | 0.84 | 4,4 | 97.6 % | 32.0 % | 0.0 % | 0.5 % | 0.0 % | 0.63/0.75 | 95.3 % | 6.8 % | - |  |
| 1270 | x12_y-9 | outer | 1.309 | 0.84 | 4,4 | 98.5 % | 28.6 % | 0.0 % | 2.7 % | 0.0 % | 0.89/0.98 | 97.1 % | 12.6 % | - |  |
| 1271 | x-46_y-1 | south-strip | 1.308 | 0.76 | 4,4 | 99.4 % | 32.9 % | 0.0 % | 1.4 % | 0.0 % | 0.56/0.80 | 97.6 % | 9.7 % | - |  |
| 1272 | x-58_y-3 | south-strip | 1.308 | 0.79 | 4,4 | 99.1 % | 35.1 % | 0.0 % | 1.0 % | 0.0 % | 0.60/0.87 | 97.9 % | 6.6 % | - |  |
| 1273 | x33_y-16 | outer | 1.308 | 0.53 | 8,0 | 99.2 % | 26.6 % | 0.0 % | 2.4 % | 0.0 % | - | 99.0 % | 0.0 % | - |  |
| 1274 | x-49_y-8 | outer | 1.308 | 0.52 | 4,4 | 98.4 % | 27.1 % | 0.0 % | 1.7 % | 0.0 % | - | 98.6 % | 0.0 % | - |  |
| 1275 | x-15_y-11 | outer | 1.308 | 0.77 | 4,4 | 99.3 % | 27.7 % | 0.0 % | 0.4 % | 0.0 % | 0.50/0.63 | 99.5 % | 0.9 % | - |  |
| 1276 | x31_y-3 | river-forest | 1.308 | 0.78 | 4,4 | 97.8 % | 41.5 % | 0.0 % | 0.1 % | 0.0 % | 0.54/0.78 | 93.1 % | 1.8 % | - |  |
| 1277 | x-13_y-15 | outer | 1.308 | 0.62 | 4,4 | 98.9 % | 36.4 % | 0.0 % | 1.4 % | 0.0 % | 0.38/0.63 | 97.8 % | 4.7 % | - |  |
| 1278 | x31_y-16 | outer | 1.307 | 0.50 | 4,4 | 99.6 % | 21.0 % | 0.0 % | 0.3 % | 0.0 % | - | 99.6 % | 0.0 % | - |  |
| 1279 | x-14_y-12 | outer | 1.307 | 0.72 | 4,4 | 99.9 % | 33.1 % | 0.0 % | 0.0 % | 0.0 % | 0.12/0.41 | 99.8 % | 1.6 % | roads |  |
| 1280 | x-19_y-9 | outer | 1.307 | 0.68 | 0,-4 | 99.3 % | 23.9 % | 0.0 % | 1.1 % | 0.0 % | - | 98.9 % | 0.4 % | - |  |
| 1281 | x31_y-15 | outer | 1.307 | 0.76 | 0,0 | 99.9 % | 19.6 % | 0.0 % | 0.0 % | 0.0 % | - | 99.8 % | 0.2 % | classes |  |
| 1282 | x-52_y-6 | outer | 1.307 | 0.74 | 4,4 | 97.1 % | 30.0 % | 0.0 % | 0.3 % | 0.0 % | 0.26/0.72 | 95.3 % | 0.7 % | - |  |
| 1283 | x3_y-16 | river-forest | 1.306 | 0.66 | 0,-4 | 97.9 % | 26.5 % | 0.0 % | 0.0 % | 0.0 % | - | 96.4 % | 1.3 % | - |  |
| 1284 | x-13_y-9 | river-forest | 1.306 | 0.72 | 8,4 | 96.2 % | 40.0 % | 0.1 % | 0.1 % | 0.0 % | 0.45/0.62 | 93.9 % | 4.0 % | - |  |
| 1285 | x-25_y-13 | outer | 1.306 | 0.69 | 4,4 | 99.7 % | 35.0 % | 0.0 % | 0.3 % | 0.0 % | 0.36/0.64 | 99.6 % | 0.1 % | - |  |
| 1286 | x-36_y-15 | outer | 1.306 | 0.72 | 4,4 | 100.0 % | 35.0 % | 0.0 % | 0.0 % | 0.0 % | 0.21/0.51 | 99.6 % | 0.0 % | roads |  |
| 1287 | x-49_y-7 | outer | 1.306 | 0.71 | 8,4 | 98.4 % | 25.3 % | 0.0 % | 0.3 % | 0.0 % | - | 97.8 % | 0.1 % | - |  |
| 1288 | x-28_y-10 | outer | 1.306 | 0.44 | 8,-4 | 98.3 % | 36.4 % | 0.0 % | 0.1 % | 0.0 % | - | 98.3 % | 0.0 % | - |  |
| 1289 | x37_y-14 | outer | 1.305 | 0.59 | 8,0 | 100.0 % | 23.6 % | 0.0 % | 2.0 % | 0.0 % | - | 100.0 % | 0.0 % | - |  |
| 1290 | x-24_y-16 | outer | 1.304 | 0.72 | 4,4 | 99.2 % | 36.4 % | 0.0 % | 0.1 % | 0.0 % | 0.19/0.48 | 97.8 % | 3.7 % | roads |  |
| 1291 | x-50_y-3 | south-strip | 1.304 | 0.83 | 4,4 | 96.7 % | 39.5 % | 0.0 % | 1.0 % | 0.0 % | 0.70/0.83 | 93.6 % | 3.3 % | - |  |
| 1292 | x-13_y-16 | outer | 1.304 | 0.66 | 4,4 | 97.9 % | 37.9 % | 0.0 % | 0.5 % | 0.0 % | 0.40/0.59 | 95.9 % | 1.4 % | - |  |
| 1293 | x-6_y-12 | outer | 1.304 | 0.49 | 4,4 | 96.3 % | 33.5 % | 0.0 % | 1.4 % | 0.0 % | 0.42/0.68 | 95.6 % | 5.5 % | - |  |
| 1294 | x1_y-13 | river-forest | 1.304 | 0.70 | 8,8 | 46.3 % | 42.6 % | 0.0 % | 0.5 % | 0.0 % | 0.46/0.56 | 22.0 % | 4.8 % | - |  |
| 1295 | x-33_y0 | inner-ring | 1.303 | 0.58 | 4,4 | 97.4 % | 34.9 % | 0.0 % | 1.8 % | 0.0 % | 0.55/0.65 | 94.5 % | 8.4 % | - |  |
| 1296 | x11_y-8 | outer | 1.303 | 0.76 | 4,4 | 98.0 % | 36.2 % | 0.0 % | 1.3 % | 0.0 % | 0.73/0.91 | 90.5 % | 17.5 % | - |  |
| 1297 | x-15_y-14 | outer | 1.302 | 0.75 | 4,4 | 99.2 % | 34.5 % | 0.0 % | 0.6 % | 0.0 % | 0.33/0.61 | 97.2 % | 10.0 % | roads |  |
| 1298 | x33_y-13 | outer | 1.301 | 0.77 | 4,4 | 98.4 % | 26.4 % | 0.0 % | 0.3 % | 0.0 % | - | 97.2 % | 0.1 % | - |  |
| 1299 | x-9_y-11 | outer | 1.300 | 0.62 | 4,4 | 97.2 % | 29.7 % | 0.0 % | 0.1 % | 0.0 % | 0.03/0.08 | 95.8 % | 0.7 % | - |  |
| 1300 | x28_y-10 | outer | 1.300 | 0.83 | 4,4 | 98.9 % | 22.5 % | 0.0 % | 0.0 % | 0.0 % | - | 98.6 % | 2.2 % | - |  |
| 1301 | x-26_y-17 | outer | 1.300 | 0.65 | 0,0 | 98.7 % | 35.1 % | 0.0 % | 0.3 % | 0.0 % | 0.30/0.51 | 98.1 % | 0.8 % | roads |  |
| 1302 | x-8_y1 | sonhos-boca | 1.300 | 0.75 | 0,4 | 94.4 % | 51.8 % | 0.0 % | 0.4 % | 0.0 % | 0.79/0.85 | 80.5 % | 5.5 % | - |  |
| 1303 | x34_y-17 | outer | 1.300 | 0.83 | 0,-4 | 99.7 % | 21.3 % | 0.0 % | 0.1 % | 0.0 % | - | 99.6 % | 0.0 % | - |  |
| 1304 | x39_y-2 | river-forest | 1.300 | 0.81 | 4,4 | 98.5 % | 37.7 % | 0.0 % | 0.1 % | 0.0 % | 0.67/0.88 | 96.0 % | 0.5 % | - |  |
| 1305 | x10_y-9 | outer | 1.300 | 0.80 | 4,4 | 98.8 % | 30.3 % | 0.0 % | 1.4 % | 0.0 % | 0.75/0.81 | 97.0 % | 1.9 % | - |  |
| 1306 | x-10_y-9 | outer | 1.299 | 0.78 | 4,4 | 99.3 % | 30.9 % | 0.0 % | 0.3 % | 0.0 % | 0.55/0.72 | 98.8 % | 1.7 % | - |  |
| 1307 | x19_y-3 | inner-ring | 1.299 | 0.82 | 4,4 | 98.3 % | 39.6 % | 0.0 % | 0.5 % | 0.0 % | 0.68/0.86 | 93.8 % | 1.0 % | - |  |
| 1308 | x-13_y-13 | outer | 1.299 | 0.49 | 8,8 | 98.6 % | 34.8 % | 0.0 % | 2.9 % | 0.0 % | 0.51/0.62 | 98.3 % | 6.3 % | - |  |
| 1309 | x-39_y-4 | inner-ring | 1.299 | 0.77 | 4,4 | 98.7 % | 33.1 % | 0.0 % | 1.3 % | 0.0 % | 0.60/0.78 | 98.8 % | 3.7 % | - |  |
| 1310 | x36_y0 | inner-ring | 1.299 | 0.71 | 4,4 | 96.4 % | 46.4 % | 0.0 % | 0.4 % | 0.0 % | 0.55/0.68 | 86.9 % | 2.6 % | - |  |
| 1311 | x-7_y-2 | sonhos-boca | 1.299 | 0.89 | 0,-4 | 99.6 % | 22.4 % | 0.0 % | 0.0 % | 0.0 % | - | 98.5 % | 0.0 % | - |  |
| 1312 | x-2_y-10 | river-forest | 1.299 | 0.53 | 0,-4 | 99.0 % | 24.6 % | 0.0 % | 0.4 % | 0.0 % | - | 98.3 % | 0.0 % | roofs_no_road |  |
| 1313 | x-46_y-6 | outer | 1.298 | 0.68 | 4,4 | 96.5 % | 34.2 % | 0.0 % | 0.4 % | 0.0 % | 0.64/0.68 | 95.4 % | 0.7 % | - |  |
| 1314 | x-10_y-14 | outer | 1.297 | 0.83 | 4,4 | 99.5 % | 30.3 % | 0.0 % | 0.5 % | 0.0 % | 0.47/0.67 | 99.4 % | 5.1 % | - |  |
| 1315 | x-8_y-5 | inner-ring | 1.297 | 0.77 | 4,4 | 96.3 % | 32.9 % | 0.0 % | 0.5 % | 0.0 % | 0.60/0.61 | 92.9 % | 6.9 % | - |  |
| 1316 | x-25_y-14 | outer | 1.297 | 0.67 | 0,-4 | 100.0 % | 37.9 % | 0.0 % | 0.1 % | 0.0 % | 0.47/0.82 | 100.0 % | 0.0 % | - |  |
| 1317 | x-44_y0 | south-strip | 1.296 | 0.59 | 4,4 | 97.7 % | 41.0 % | 0.0 % | 2.0 % | 0.0 % | 0.64/0.93 | 96.7 % | 11.7 % | - |  |
| 1318 | x-35_y-11 | outer | 1.296 | 0.70 | 4,4 | 98.8 % | 33.1 % | 0.0 % | 0.3 % | 0.0 % | 0.56/0.74 | 97.8 % | 3.3 % | - |  |
| 1319 | x-7_y-11 | outer | 1.296 | 0.68 | 8,8 | 97.9 % | 27.7 % | 0.0 % | 0.4 % | 0.0 % | - | 97.1 % | 1.2 % | - |  |
| 1320 | x28_y-16 | outer | 1.295 | 0.61 | 0,-8 | 100.0 % | 22.7 % | 0.0 % | 1.0 % | 0.0 % | - | 99.8 % | 0.0 % | - |  |
| 1321 | x16_y-5 | river-forest | 1.295 | 0.71 | 0,0 | 95.7 % | 34.0 % | 0.0 % | 0.0 % | 0.0 % | - | 95.1 % | 0.0 % | - |  |
| 1322 | x19_y-10 | outer | 1.295 | 0.50 | 0,-4 | 93.5 % | 41.0 % | 0.0 % | 0.0 % | 0.0 % | - | 92.5 % | 0.0 % | - |  |
| 1323 | x40_y-8 | outer | 1.295 | 0.73 | 0,-4 | 99.7 % | 21.5 % | 0.0 % | 0.0 % | 0.0 % | - | 99.6 % | 0.0 % | - |  |
| 1324 | x-14_y1 | inner-ring | 1.294 | 0.76 | 8,8 | 94.0 % | 40.5 % | 0.0 % | 1.1 % | 0.0 % | 0.74/0.92 | 88.7 % | 29.3 % | - |  |
| 1325 | x-16_y-12 | outer | 1.294 | 0.73 | 4,4 | 98.6 % | 35.1 % | 0.0 % | 1.1 % | 0.0 % | 0.31/0.52 | 97.6 % | 6.4 % | roads |  |
| 1326 | x-17_y-16 | outer | 1.294 | 0.59 | 8,8 | 99.7 % | 30.8 % | 0.0 % | 2.3 % | 0.0 % | 0.49/0.65 | 99.7 % | 6.0 % | - |  |
| 1327 | x-3_y1 | sonhos-boca | 1.294 | 0.73 | 4,4 | 43.9 % | 36.5 % | 0.0 % | 3.1 % | 0.0 % | 0.88/0.95 | 23.3 % | 1.9 % | - |  |
| 1328 | x28_y2 | inner-ring | 1.294 | 0.12 | -4,-32 | 5.8 % | 14.3 % | 0.0 % | 40.9 % | 0.0 % | - | 20.6 % | 0.0 % | - |  |
| 1329 | x-50_y-9 | outer | 1.294 | 0.59 | 4,0 | 99.5 % | 23.9 % | 0.0 % | 0.9 % | 0.0 % | - | 99.5 % | 0.0 % | - |  |
| 1330 | x30_y-13 | outer | 1.294 | 0.81 | 0,-4 | 100.0 % | 20.9 % | 0.0 % | 0.1 % | 0.0 % | - | 100.0 % | 0.0 % | - |  |
| 1331 | x15_y-14 | outer | 1.293 | 0.73 | 4,4 | 99.7 % | 35.7 % | 0.0 % | 8.7 % | 0.0 % | 0.41/0.71 | 99.9 % | 36.4 % | - |  |
| 1332 | x37_y-12 | outer | 1.293 | 0.63 | 0,-4 | 98.3 % | 26.0 % | 0.0 % | 0.1 % | 0.0 % | - | 98.4 % | 0.0 % | - |  |
| 1333 | x-23_y-13 | outer | 1.292 | 0.75 | 4,8 | 99.2 % | 33.0 % | 0.0 % | 0.6 % | 0.0 % | 0.40/0.61 | 99.5 % | 3.3 % | - |  |
| 1334 | x-50_y-6 | outer | 1.292 | 0.70 | 4,4 | 99.9 % | 21.1 % | 0.0 % | 0.0 % | 0.0 % | - | 99.9 % | 0.0 % | - |  |
| 1335 | x-46_y1 | south-strip | 1.292 | 0.79 | 4,4 | 96.2 % | 45.2 % | 0.0 % | 0.3 % | 0.0 % | 0.61/0.92 | 96.3 % | 5.4 % | - |  |
| 1336 | x-51_y-8 | outer | 1.291 | 0.72 | 0,-4 | 99.6 % | 23.2 % | 0.0 % | 0.4 % | 0.0 % | - | 99.3 % | 0.0 % | - |  |
| 1337 | x2_y-16 | river-forest | 1.290 | 0.65 | 0,-4 | 98.8 % | 26.2 % | 0.0 % | 0.0 % | 0.0 % | - | 97.2 % | 0.0 % | - |  |
| 1338 | x28_y-14 | outer | 1.290 | 0.64 | 0,0 | 98.6 % | 27.0 % | 0.0 % | 0.9 % | 0.0 % | - | 98.6 % | 0.0 % | - |  |
| 1339 | x33_y-7 | outer | 1.290 | 0.71 | 0,-4 | 100.0 % | 21.9 % | 0.0 % | 0.4 % | 0.0 % | - | 99.9 % | 0.0 % | - |  |
| 1340 | x17_y-10 | outer | 1.289 | 0.47 | 0,-4 | 97.5 % | 40.0 % | 0.1 % | 0.0 % | 0.0 % | 0.09/0.19 | 97.3 % | 0.0 % | - |  |
| 1341 | x-8_y-10 | outer | 1.288 | 0.74 | 0,-4 | 98.2 % | 26.8 % | 0.0 % | 0.0 % | 0.0 % | - | 97.9 % | 0.1 % | - |  |
| 1342 | x14_y-7 | outer | 1.288 | 0.70 | 0,-4 | 95.6 % | 37.9 % | 0.0 % | 0.0 % | 0.0 % | 0.45/0.48 | 93.7 % | 0.0 % | - |  |
| 1343 | x-17_y-11 | outer | 1.288 | 0.74 | 4,4 | 99.9 % | 31.1 % | 0.0 % | 3.3 % | 0.0 % | 0.68/0.75 | 99.6 % | 1.7 % | - |  |
| 1344 | x28_y-17 | outer | 1.288 | 0.56 | 0,-4 | 99.3 % | 24.6 % | 0.0 % | 0.5 % | 0.0 % | - | 99.0 % | 0.0 % | - |  |
| 1345 | x-3_y-14 | outer | 1.288 | 0.74 | 8,4 | 99.5 % | 34.7 % | 0.0 % | 1.3 % | 0.0 % | 0.26/0.45 | 99.5 % | 0.8 % | - |  |
| 1346 | x-6_y-14 | outer | 1.288 | 0.80 | 4,4 | 97.3 % | 37.6 % | 0.0 % | 2.7 % | 0.0 % | 0.38/0.51 | 93.9 % | 13.3 % | - |  |
| 1347 | x-7_y-10 | outer | 1.288 | 0.69 | 0,0 | 98.4 % | 26.8 % | 0.0 % | 0.1 % | 0.0 % | - | 97.8 % | 0.1 % | - |  |
| 1348 | x-29_y-8 | outer | 1.288 | 0.41 | 8,4 | 98.6 % | 44.9 % | 0.0 % | 0.0 % | 0.0 % | - | 98.1 % | 0.0 % | - |  |
| 1349 | x-4_y-4 | river-forest | 1.288 | 0.54 | 4,8 | 29.7 % | 38.0 % | 0.0 % | 1.5 % | 0.0 % | - | 21.2 % | 0.0 % | - |  |
| 1350 | x-8_y-7 | river-forest | 1.288 | 0.69 | 0,-8 | 98.6 % | 27.3 % | 0.0 % | 0.0 % | 0.0 % | - | 96.7 % | 0.0 % | - |  |
| 1351 | x-7_y-5 | inner-ring | 1.288 | 0.78 | 4,4 | 96.1 % | 35.9 % | 0.0 % | 0.5 % | 0.0 % | 0.88/0.95 | 91.2 % | 12.5 % | - |  |
| 1352 | x16_y0 | inner-ring | 1.288 | 0.73 | 0,4 | 96.3 % | 47.1 % | 0.0 % | 0.3 % | 0.0 % | 0.61/0.75 | 88.2 % | 1.8 % | - |  |
| 1353 | x-34_y-8 | outer | 1.288 | 0.50 | 4,0 | 96.3 % | 34.9 % | 0.0 % | 0.4 % | 0.0 % | 0.79/0.59 | 95.0 % | 0.6 % | - |  |
| 1354 | x7_y-14 | outer | 1.288 | 0.72 | 0,-4 | 98.0 % | 29.9 % | 0.0 % | 0.4 % | 0.0 % | - | 96.1 % | 0.0 % | - |  |
| 1355 | x38_y-14 | outer | 1.287 | 0.78 | 0,-4 | 99.7 % | 23.7 % | 0.0 % | 0.8 % | 0.0 % | - | 99.7 % | 0.0 % | - |  |
| 1356 | x34_y-14 | outer | 1.287 | 0.71 | 4,4 | 99.7 % | 23.3 % | 0.0 % | 0.3 % | 0.0 % | - | 99.1 % | 0.0 % | - |  |
| 1357 | x-30_y-11 | outer | 1.287 | 0.41 | 4,0 | 99.6 % | 40.6 % | 0.0 % | 0.0 % | 0.0 % | - | 99.7 % | 0.0 % | - |  |
| 1358 | x36_y-14 | outer | 1.287 | 0.78 | 0,-4 | 98.9 % | 25.3 % | 0.0 % | 0.1 % | 0.0 % | - | 98.5 % | 0.0 % | - |  |
| 1359 | x-50_y2 | south-strip | 1.286 | 0.68 | 4,4 | 97.7 % | 45.9 % | 0.0 % | 3.7 % | 0.0 % | 0.68/0.91 | 93.2 % | 11.0 % | - |  |
| 1360 | x-27_y1 | inner-ring | 1.286 | 0.72 | 4,4 | 94.2 % | 37.4 % | 0.0 % | 1.5 % | 0.0 % | 0.84/0.94 | 90.1 % | 26.3 % | - |  |
| 1361 | x-8_y-2 | sonhos-boca | 1.286 | 0.84 | 0,0 | 99.7 % | 22.2 % | 0.0 % | 0.0 % | 0.0 % | - | 99.8 % | 0.0 % | - |  |
| 1362 | x-8_y-8 | outer | 1.286 | 0.74 | 4,4 | 99.2 % | 25.5 % | 0.0 % | 0.0 % | 0.0 % | - | 97.5 % | 0.0 % | - |  |
| 1363 | x17_y-17 | outer | 1.285 | 0.72 | 4,4 | 98.4 % | 29.9 % | 0.0 % | 3.3 % | 0.0 % | 0.61/0.78 | 98.1 % | 23.4 % | - |  |
| 1364 | x-34_y-3 | inner-ring | 1.284 | 0.80 | 4,4 | 98.7 % | 37.2 % | 0.0 % | 1.4 % | 0.0 % | 0.57/0.73 | 94.1 % | 7.0 % | - |  |
| 1365 | x-1_y-8 | river-forest | 1.284 | 0.66 | 8,4 | 99.1 % | 25.5 % | 0.0 % | 1.0 % | 0.0 % | - | 98.0 % | 3.8 % | roofs_no_road |  |
| 1366 | x-2_y-8 | river-forest | 1.284 | 0.76 | 0,-4 | 35.8 % | 39.4 % | 0.0 % | 0.4 % | 0.0 % | - | 21.6 % | 0.1 % | - |  |
| 1367 | x-3_y-8 | river-forest | 1.283 | 0.65 | 0,-4 | 97.9 % | 29.2 % | 0.0 % | 0.0 % | 0.0 % | - | 96.7 % | 0.0 % | - |  |
| 1368 | x10_y-10 | outer | 1.283 | 0.72 | 0,-4 | 98.3 % | 27.1 % | 0.0 % | 0.0 % | 0.0 % | - | 97.6 % | 0.8 % | - |  |
| 1369 | x1_y-3 | inner-ring | 1.282 | 0.70 | 4,4 | 99.0 % | 28.9 % | 0.0 % | 0.1 % | 0.0 % | 0.38/0.54 | 98.7 % | 8.9 % | - |  |
| 1370 | x-16_y-6 | inner-ring | 1.282 | 0.76 | 4,4 | 97.2 % | 35.1 % | 0.0 % | 1.1 % | 0.0 % | 0.56/0.75 | 92.4 % | 23.6 % | - |  |
| 1371 | x-18_y-14 | outer | 1.282 | 0.74 | 4,4 | 99.0 % | 35.8 % | 0.0 % | 2.3 % | 0.0 % | 0.69/0.82 | 97.3 % | 3.3 % | - |  |
| 1372 | x-3_y-15 | outer | 1.282 | 0.79 | 4,4 | 98.3 % | 38.4 % | 0.0 % | 1.1 % | 0.0 % | 0.44/0.59 | 96.0 % | 1.5 % | - |  |
| 1373 | x36_y-13 | outer | 1.282 | 0.77 | 0,-4 | 99.6 % | 23.2 % | 0.0 % | 0.0 % | 0.0 % | - | 99.4 % | 0.0 % | - |  |
| 1374 | x-19_y-16 | outer | 1.281 | 0.66 | 4,4 | 99.3 % | 35.3 % | 0.0 % | 0.4 % | 0.0 % | 0.15/0.39 | 98.8 % | 3.7 % | roads |  |
| 1375 | x-47_y-3 | south-strip | 1.280 | 0.76 | 4,4 | 98.7 % | 37.1 % | 0.0 % | 1.0 % | 0.0 % | 0.66/0.83 | 97.0 % | 2.7 % | - |  |
| 1376 | x-13_y-12 | outer | 1.280 | 0.61 | 4,4 | 98.8 % | 36.6 % | 0.0 % | 0.3 % | 0.0 % | 0.33/0.56 | 97.7 % | 4.4 % | roads |  |
| 1377 | x22_y-1 | inner-ring | 1.280 | 0.81 | 4,4 | 95.5 % | 46.8 % | 0.0 % | 0.1 % | 0.0 % | 0.86/0.96 | 89.0 % | 0.7 % | - |  |
| 1378 | x-25_y1 | inner-ring | 1.279 | 0.71 | 0,0 | 90.6 % | 34.6 % | 0.0 % | 3.4 % | 0.0 % | 0.85/0.93 | 88.5 % | 56.7 % | - |  |
| 1379 | x-29_y-12 | outer | 1.279 | 0.41 | 4,4 | 99.6 % | 42.4 % | 0.0 % | 0.0 % | 0.0 % | - | 98.7 % | 0.0 % | - |  |
| 1380 | x-49_y-3 | south-strip | 1.279 | 0.81 | 4,4 | 99.3 % | 33.3 % | 0.0 % | 0.6 % | 0.0 % | 0.69/0.83 | 98.0 % | 1.3 % | - |  |
| 1381 | x34_y-16 | outer | 1.279 | 0.70 | 4,4 | 100.0 % | 24.3 % | 0.0 % | 0.9 % | 0.0 % | - | 99.6 % | 0.0 % | - |  |
| 1382 | x-47_y-12 | outer | 1.279 | 0.58 | 4,4 | 97.9 % | 29.3 % | 0.0 % | 0.1 % | 0.0 % | - | 97.3 % | 0.0 % | - |  |
| 1383 | x-36_y-5 | river-forest | 1.278 | 0.78 | 0,0 | 94.7 % | 39.6 % | 0.0 % | 0.0 % | 0.0 % | 0.73/0.65 | 92.9 % | 0.5 % | - |  |
| 1384 | x-10_y-13 | outer | 1.278 | 0.69 | 4,4 | 99.5 % | 32.3 % | 0.0 % | 0.0 % | 0.0 % | 0.35/0.56 | 99.2 % | 3.7 % | - |  |
| 1385 | x4_y-6 | inner-ring | 1.278 | 0.79 | 4,4 | 94.1 % | 44.4 % | 0.0 % | 0.3 % | 0.0 % | 0.71/0.87 | 83.4 % | 29.2 % | - |  |
| 1386 | x30_y-16 | outer | 1.278 | 0.64 | 8,4 | 100.0 % | 23.1 % | 0.0 % | 0.4 % | 0.0 % | - | 99.9 % | 0.0 % | - |  |
| 1387 | x33_y-17 | outer | 1.277 | 0.56 | 4,0 | 100.0 % | 24.3 % | 0.0 % | 1.0 % | 0.0 % | - | 100.0 % | 0.0 % | - |  |
| 1388 | x-7_y-14 | outer | 1.277 | 0.60 | 4,4 | 99.1 % | 34.3 % | 0.0 % | 0.3 % | 0.0 % | 0.45/0.63 | 98.2 % | 1.6 % | - |  |
| 1389 | x38_y-3 | river-forest | 1.277 | 0.78 | 4,4 | 98.8 % | 34.0 % | 0.0 % | 0.3 % | 0.0 % | 0.77/0.89 | 96.8 % | 0.1 % | - |  |
| 1390 | x29_y-16 | outer | 1.277 | 0.57 | 4,0 | 99.7 % | 23.3 % | 0.0 % | 0.0 % | 0.0 % | - | 99.6 % | 0.0 % | - |  |
| 1391 | x-11_y-16 | outer | 1.276 | 0.72 | 4,4 | 97.4 % | 35.8 % | 0.0 % | 1.9 % | 0.0 % | 0.55/0.61 | 96.7 % | 4.3 % | - |  |
| 1392 | x-4_y-5 | river-forest | 1.276 | 0.67 | 4,4 | 37.3 % | 37.5 % | 0.0 % | 0.5 % | 0.0 % | - | 22.4 % | 0.0 % | - |  |
| 1393 | x-8_y-13 | outer | 1.276 | 0.70 | 4,4 | 97.3 % | 33.6 % | 0.0 % | 0.3 % | 0.0 % | 0.41/0.44 | 95.1 % | 1.8 % | - |  |
| 1394 | x25_y-10 | outer | 1.275 | 0.77 | 0,-4 | 99.1 % | 25.8 % | 0.0 % | 0.3 % | 0.0 % | - | 99.0 % | 0.0 % | - |  |
| 1395 | x-40_y-2 | inner-ring | 1.275 | 0.70 | 4,4 | 96.1 % | 42.6 % | 0.0 % | 2.9 % | 0.0 % | 0.85/0.93 | 91.7 % | 12.0 % | - |  |
| 1396 | x5_y-4 | inner-ring | 1.274 | 0.84 | 4,4 | 97.7 % | 37.4 % | 0.0 % | 1.7 % | 0.0 % | 0.83/0.93 | 93.1 % | 10.6 % | - |  |
| 1397 | x-42_y-16 | outer | 1.274 | 0.65 | 0,-4 | 100.0 % | 22.6 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | 0.0 % | - |  |
| 1398 | x26_y-5 | outer | 1.274 | 0.48 | 4,0 | 98.7 % | 31.6 % | 0.0 % | 0.0 % | 0.0 % | - | 98.0 % | 0.0 % | - |  |
| 1399 | x39_y1 | inner-ring | 1.274 | 0.26 | 16,32 | 24.7 % | 11.6 % | 0.0 % | 46.6 % | 0.0 % | 0.48/0.79 | 33.6 % | 8.6 % | - |  |
| 1400 | x25_y-1 | inner-ring | 1.274 | 0.73 | 4,4 | 97.0 % | 41.1 % | 0.0 % | 1.0 % | 0.0 % | 0.82/0.94 | 95.5 % | 0.7 % | - |  |
| 1401 | x-21_y-15 | outer | 1.273 | 0.68 | 4,4 | 99.6 % | 34.2 % | 0.0 % | 0.4 % | 0.0 % | 0.26/0.51 | 99.4 % | 5.6 % | roads |  |
| 1402 | x-40_y-1 | inner-ring | 1.273 | 0.73 | 4,4 | 96.4 % | 40.5 % | 0.0 % | 1.3 % | 0.0 % | 0.62/0.79 | 93.8 % | 13.2 % | - |  |
| 1403 | x-55_y-3 | south-strip | 1.273 | 0.84 | 4,4 | 99.5 % | 33.4 % | 0.0 % | 0.4 % | 0.0 % | 0.62/0.85 | 99.0 % | 6.5 % | - |  |
| 1404 | x-42_y-6 | outer | 1.272 | 0.68 | 8,4 | 99.9 % | 34.4 % | 0.0 % | 0.8 % | 0.0 % | 0.40/0.61 | 99.8 % | 0.9 % | - |  |
| 1405 | x6_y-10 | outer | 1.272 | 0.75 | 4,4 | 98.4 % | 35.3 % | 0.0 % | 3.4 % | 0.0 % | 0.84/0.93 | 95.8 % | 12.7 % | - |  |
| 1406 | x41_y-5 | outer | 1.272 | 0.76 | 4,4 | 98.8 % | 28.2 % | 0.0 % | 0.5 % | 0.0 % | 0.91/0.88 | 97.6 % | 0.9 % | - |  |
| 1407 | x-34_y0 | inner-ring | 1.271 | 0.68 | 4,4 | 98.5 % | 36.9 % | 0.0 % | 3.6 % | 0.0 % | 0.73/0.94 | 94.6 % | 24.2 % | - |  |
| 1408 | x-33_y-6 | outer | 1.271 | 0.68 | 4,4 | 99.2 % | 45.0 % | 0.3 % | 0.0 % | 0.0 % | 0.30/0.69 | 99.3 % | 0.7 % | roads |  |
| 1409 | x-46_y0 | south-strip | 1.271 | 0.76 | 4,4 | 97.7 % | 41.8 % | 0.0 % | 1.0 % | 0.0 % | 0.77/0.91 | 93.1 % | 2.6 % | - |  |
| 1410 | x-22_y-3 | inner-ring | 1.271 | 0.79 | 4,4 | 98.4 % | 35.9 % | 0.0 % | 1.7 % | 0.0 % | 0.64/0.81 | 96.2 % | 12.2 % | - |  |
| 1411 | x-50_y-8 | outer | 1.270 | 0.70 | 4,4 | 99.7 % | 25.4 % | 0.0 % | 0.8 % | 0.0 % | - | 99.7 % | 0.0 % | - |  |
| 1412 | x-12_y-12 | outer | 1.270 | 0.60 | 8,8 | 98.3 % | 37.8 % | 0.0 % | 0.9 % | 0.0 % | 0.46/0.62 | 95.8 % | 4.7 % | - |  |
| 1413 | x-1_y-11 | river-forest | 1.270 | 0.76 | 4,4 | 99.3 % | 24.4 % | 0.0 % | 0.0 % | 0.0 % | - | 99.1 % | 1.8 % | - |  |
| 1414 | x21_y-10 | outer | 1.270 | 0.69 | 4,0 | 97.6 % | 29.7 % | 0.0 % | 0.0 % | 0.0 % | - | 98.1 % | 0.0 % | - |  |
| 1415 | x-5_y-13 | outer | 1.270 | 0.64 | 0,0 | 98.6 % | 29.2 % | 0.0 % | 0.9 % | 0.0 % | - | 97.7 % | 1.4 % | - |  |
| 1416 | x-9_y-13 | outer | 1.270 | 0.59 | 8,0 | 98.0 % | 30.2 % | 0.0 % | 0.5 % | 0.0 % | - | 97.6 % | 0.5 % | - |  |
| 1417 | x-8_y-11 | outer | 1.269 | 0.60 | 4,4 | 98.2 % | 29.0 % | 0.0 % | 0.4 % | 0.0 % | 0.54/0.41 | 97.1 % | 2.7 % | - |  |
| 1418 | x10_y-7 | outer | 1.269 | 0.87 | 4,4 | 99.7 % | 32.4 % | 0.0 % | 1.7 % | 0.0 % | 0.72/0.86 | 98.8 % | 5.5 % | - |  |
| 1419 | x-2_y-11 | outer | 1.269 | 0.63 | 0,-4 | 99.7 % | 24.4 % | 0.0 % | 0.1 % | 0.0 % | - | 99.6 % | 0.0 % | - |  |
| 1420 | x-16_y-5 | inner-ring | 1.268 | 0.80 | 4,4 | 96.9 % | 41.1 % | 0.0 % | 1.1 % | 0.0 % | 0.62/0.80 | 93.5 % | 11.5 % | - |  |
| 1421 | x11_y-15 | outer | 1.268 | 0.68 | 4,4 | 98.3 % | 24.8 % | 0.0 % | 4.6 % | 0.0 % | - | 97.6 % | 26.7 % | roofs_no_road |  |
| 1422 | x-50_y-4 | river-forest | 1.268 | 0.71 | 0,-4 | 98.0 % | 28.7 % | 0.0 % | 0.0 % | 0.0 % | - | 98.5 % | 0.0 % | - |  |
| 1423 | x-10_y-11 | outer | 1.268 | 0.58 | 0,0 | 98.8 % | 31.6 % | 0.0 % | 2.0 % | 0.0 % | - | 97.8 % | 0.6 % | - |  |
| 1424 | x-16_y-2 | inner-ring | 1.268 | 0.72 | 4,4 | 99.3 % | 35.7 % | 0.0 % | 1.3 % | 0.0 % | 0.72/0.89 | 98.4 % | 2.4 % | - |  |
| 1425 | x28_y-9 | outer | 1.268 | 0.78 | 0,-4 | 98.7 % | 28.0 % | 0.0 % | 0.4 % | 0.0 % | - | 98.6 % | 0.0 % | - |  |
| 1426 | x-12_y-3 | inner-ring | 1.268 | 0.68 | 8,8 | 95.0 % | 50.7 % | 0.0 % | 1.1 % | 0.0 % | 0.80/0.94 | 88.5 % | 7.7 % | - |  |
| 1427 | x-34_y-9 | outer | 1.267 | 0.58 | 0,-4 | 96.4 % | 35.5 % | 0.1 % | 0.3 % | 0.0 % | 0.64/0.57 | 95.9 % | 0.3 % | - |  |
| 1428 | x-41_y-8 | outer | 1.267 | 0.66 | 4,4 | 98.6 % | 35.3 % | 0.4 % | 0.1 % | 0.0 % | 0.44/0.55 | 97.3 % | 1.2 % | - |  |
| 1429 | x5_y-3 | inner-ring | 1.267 | 0.79 | 4,4 | 97.5 % | 45.3 % | 0.0 % | 0.5 % | 0.0 % | 0.76/0.92 | 88.9 % | 6.4 % | - |  |
| 1430 | x-45_y-1 | south-strip | 1.267 | 0.81 | 4,4 | 98.7 % | 35.4 % | 0.0 % | 1.3 % | 0.0 % | 0.55/0.80 | 97.8 % | 15.4 % | - |  |
| 1431 | x-40_y-7 | outer | 1.266 | 0.60 | 8,4 | 99.0 % | 35.4 % | 0.0 % | 0.6 % | 0.0 % | 0.44/0.61 | 98.8 % | 2.4 % | - |  |
| 1432 | x22_y-2 | inner-ring | 1.266 | 0.73 | 0,-4 | 96.5 % | 34.0 % | 0.0 % | 0.0 % | 0.0 % | - | 96.4 % | 0.0 % | - |  |
| 1433 | x4_y-17 | river-forest | 1.266 | 0.60 | 0,-4 | 99.6 % | 27.7 % | 0.0 % | 1.3 % | 0.0 % | - | 98.9 % | 0.4 % | - |  |
| 1434 | x-19_y-10 | outer | 1.266 | 0.63 | 4,4 | 97.3 % | 31.7 % | 0.0 % | 0.0 % | 0.0 % | - | 97.1 % | 0.1 % | - |  |
| 1435 | x-22_y-11 | outer | 1.265 | 0.44 | 0,-4 | 99.7 % | 37.2 % | 0.0 % | 0.4 % | 0.0 % | - | 99.2 % | 0.9 % | - |  |
| 1436 | x-2_y-4 | river-forest | 1.265 | 0.74 | 0,-4 | 99.7 % | 24.4 % | 0.0 % | 0.0 % | 0.0 % | - | 99.7 % | 0.0 % | - |  |
| 1437 | x18_y-5 | river-forest | 1.265 | 0.75 | 0,0 | 96.4 % | 35.0 % | 0.0 % | 0.0 % | 0.0 % | - | 95.7 % | 0.0 % | - |  |
| 1438 | x22_y-6 | outer | 1.265 | 0.76 | 4,4 | 97.8 % | 31.4 % | 0.0 % | 0.0 % | 0.0 % | - | 96.5 % | 0.0 % | - |  |
| 1439 | x-12_y-4 | inner-ring | 1.264 | 0.77 | 0,4 | 97.2 % | 41.2 % | 0.0 % | 2.4 % | 0.0 % | 0.78/0.85 | 94.7 % | 3.0 % | - |  |
| 1440 | x41_y0 | inner-ring | 1.264 | 0.61 | 8,4 | 97.7 % | 45.9 % | 0.0 % | 1.8 % | 0.0 % | 0.67/0.85 | 90.3 % | 9.2 % | - |  |
| 1441 | x35_y-2 | river-forest | 1.264 | 0.77 | 4,4 | 98.4 % | 45.8 % | 0.0 % | 0.4 % | 0.0 % | 0.57/0.82 | 93.3 % | 1.0 % | - |  |
| 1442 | x35_y1 | inner-ring | 1.264 | 0.53 | 0,4 | 40.3 % | 22.6 % | 0.0 % | 24.1 % | 0.0 % | 0.38/0.77 | 38.9 % | 7.9 % | - |  |
| 1443 | x-19_y-15 | outer | 1.263 | 0.69 | 4,4 | 99.6 % | 35.9 % | 0.3 % | 1.1 % | 0.0 % | 0.31/0.53 | 99.2 % | 6.8 % | roads |  |
| 1444 | x-12_y-14 | outer | 1.262 | 0.74 | 4,4 | 99.6 % | 36.6 % | 0.0 % | 1.8 % | 0.0 % | 0.55/0.77 | 99.2 % | 6.5 % | - |  |
| 1445 | x10_y-16 | outer | 1.262 | 0.73 | 4,-4 | 99.7 % | 23.0 % | 0.0 % | 2.8 % | 0.0 % | - | 99.8 % | 14.4 % | - |  |
| 1446 | x18_y-7 | outer | 1.262 | 0.78 | 4,4 | 95.4 % | 38.0 % | 0.0 % | 0.0 % | 0.0 % | - | 95.0 % | 0.0 % | - |  |
| 1447 | x-42_y-11 | outer | 1.262 | 0.60 | 8,4 | 97.5 % | 33.1 % | 0.0 % | 0.0 % | 0.0 % | 0.42/0.44 | 95.6 % | 1.8 % | - |  |
| 1448 | x-19_y-12 | outer | 1.261 | 0.74 | 4,4 | 97.9 % | 30.4 % | 0.0 % | 1.1 % | 0.0 % | - | 96.8 % | 6.4 % | - |  |
| 1449 | x18_y-8 | outer | 1.261 | 0.81 | 0,-4 | 98.1 % | 30.6 % | 0.0 % | 0.0 % | 0.0 % | - | 97.1 % | 0.0 % | - |  |
| 1450 | x-45_y-11 | outer | 1.261 | 0.58 | 4,4 | 97.1 % | 37.2 % | 0.5 % | 0.0 % | 0.0 % | 0.54/0.37 | 94.4 % | 0.3 % | - |  |
| 1451 | x12_y-16 | outer | 1.261 | 0.69 | 8,8 | 96.8 % | 43.5 % | 0.0 % | 9.3 % | 0.0 % | 0.29/0.83 | 96.8 % | 17.3 % | - |  |
| 1452 | x-44_y-3 | south-strip | 1.260 | 0.82 | 4,4 | 99.6 % | 37.0 % | 0.0 % | 0.8 % | 0.0 % | 0.64/0.84 | 98.5 % | 1.9 % | - |  |
| 1453 | x-15_y-5 | inner-ring | 1.259 | 0.80 | 4,4 | 97.7 % | 40.7 % | 0.0 % | 1.0 % | 0.0 % | 0.71/0.82 | 93.3 % | 5.2 % | - |  |
| 1454 | x-36_y-4 | inner-ring | 1.259 | 0.64 | 4,4 | 96.6 % | 42.1 % | 0.0 % | 0.3 % | 0.0 % | 0.63/0.78 | 95.9 % | 1.8 % | - |  |
| 1455 | x-26_y-5 | river-forest | 1.258 | 0.44 | 4,4 | 97.7 % | 42.6 % | 0.0 % | 0.0 % | 0.0 % | - | 97.4 % | 0.0 % | - |  |
| 1456 | x12_y-5 | river-forest | 1.258 | 0.85 | 4,4 | 97.3 % | 46.6 % | 0.0 % | 0.0 % | 0.0 % | 0.59/0.84 | 92.6 % | 5.3 % | - |  |
| 1457 | x26_y2 | inner-ring | 1.258 | 0.08 | -8,-32 | 9.5 % | 17.1 % | 0.0 % | 36.0 % | 0.0 % | - | 24.2 % | 0.0 % | - |  |
| 1458 | x13_y-1 | inner-ring | 1.258 | 0.80 | 0,4 | 96.7 % | 47.9 % | 0.0 % | 0.8 % | 0.0 % | 0.82/0.92 | 89.4 % | 0.6 % | - |  |
| 1459 | x29_y-17 | outer | 1.257 | 0.66 | 4,4 | 99.9 % | 24.8 % | 0.0 % | 0.0 % | 0.0 % | - | 99.7 % | 0.0 % | - |  |
| 1460 | x21_y-2 | inner-ring | 1.256 | 0.78 | 4,4 | 93.6 % | 47.5 % | 0.0 % | 0.1 % | 0.0 % | 0.93/0.90 | 86.3 % | 7.3 % | - |  |
| 1461 | x-38_y-16 | outer | 1.255 | 0.68 | 4,4 | 97.4 % | 34.0 % | 0.0 % | 0.3 % | 0.0 % | - | 96.2 % | 0.0 % | - |  |
| 1462 | x24_y-16 | outer | 1.255 | 0.70 | 4,4 | 99.9 % | 20.5 % | 0.0 % | 2.3 % | 0.0 % | - | 99.8 % | 18.0 % | - |  |
| 1463 | x12_y-13 | outer | 1.255 | 0.60 | 4,4 | 99.5 % | 32.8 % | 0.0 % | 1.3 % | 0.0 % | 0.51/0.65 | 98.7 % | 6.3 % | - |  |
| 1464 | x10_y-14 | outer | 1.254 | 0.72 | 0,-4 | 99.7 % | 27.9 % | 0.0 % | 1.0 % | 0.0 % | - | 99.2 % | 0.2 % | - |  |
| 1465 | x-6_y-13 | outer | 1.254 | 0.72 | 4,4 | 97.5 % | 33.2 % | 0.0 % | 0.0 % | 0.0 % | 0.29/0.66 | 96.2 % | 0.4 % | - |  |
| 1466 | x40_y-5 | outer | 1.254 | 0.82 | 4,4 | 98.3 % | 30.8 % | 0.0 % | 1.4 % | 0.0 % | 0.95/0.82 | 97.3 % | 5.5 % | - |  |
| 1467 | x-36_y-1 | inner-ring | 1.253 | 0.64 | 4,8 | 95.8 % | 47.1 % | 0.0 % | 4.0 % | 0.0 % | 0.82/0.91 | 91.7 % | 13.0 % | - |  |
| 1468 | x-18_y-13 | outer | 1.253 | 0.76 | 4,4 | 98.9 % | 40.8 % | 0.0 % | 1.0 % | 0.0 % | 0.57/0.83 | 96.5 % | 8.9 % | - |  |
| 1469 | x-11_y-13 | outer | 1.253 | 0.77 | 4,4 | 100.0 % | 34.7 % | 0.0 % | 0.6 % | 0.0 % | 0.25/0.57 | 100.0 % | 13.9 % | roads |  |
| 1470 | x-15_y-9 | river-forest | 1.253 | 0.65 | 8,4 | 96.8 % | 40.4 % | 0.1 % | 1.4 % | 0.0 % | 0.75/0.69 | 88.6 % | 10.9 % | - |  |
| 1471 | x-17_y-14 | outer | 1.252 | 0.84 | 4,4 | 97.7 % | 40.4 % | 0.0 % | 1.1 % | 0.0 % | 0.52/0.62 | 94.7 % | 3.1 % | - |  |
| 1472 | x-17_y-9 | outer | 1.251 | 0.79 | 4,4 | 97.0 % | 34.7 % | 0.0 % | 0.3 % | 0.0 % | 0.82/0.81 | 93.6 % | 6.3 % | - |  |
| 1473 | x7_y-3 | inner-ring | 1.250 | 0.87 | 4,4 | 98.4 % | 35.0 % | 0.0 % | 1.7 % | 0.0 % | 0.57/0.82 | 97.1 % | 24.0 % | - |  |
| 1474 | x-20_y-10 | outer | 1.250 | 0.73 | 0,-4 | 99.6 % | 26.9 % | 0.0 % | 0.1 % | 0.0 % | - | 99.1 % | 0.1 % | - |  |
| 1475 | x-9_y-9 | outer | 1.250 | 0.74 | 4,4 | 99.2 % | 31.4 % | 0.0 % | 0.3 % | 0.0 % | 0.74/0.81 | 98.7 % | 0.7 % | - |  |
| 1476 | x-24_y-8 | outer | 1.249 | 0.42 | 4,0 | 99.6 % | 41.6 % | 0.0 % | 0.0 % | 0.0 % | - | 99.5 % | 0.0 % | - |  |
| 1477 | x-52_y-2 | south-strip | 1.249 | 0.66 | 4,4 | 99.4 % | 40.9 % | 0.0 % | 1.0 % | 0.0 % | 0.56/0.82 | 99.2 % | 3.0 % | - |  |
| 1478 | x26_y-2 | river-forest | 1.248 | 0.84 | 4,4 | 97.3 % | 39.6 % | 0.0 % | 0.1 % | 0.0 % | 0.83/0.88 | 93.9 % | 0.1 % | - |  |
| 1479 | x-47_y-6 | outer | 1.248 | 0.62 | 4,4 | 98.1 % | 30.9 % | 0.0 % | 0.0 % | 0.0 % | 0.70/0.86 | 98.1 % | 0.0 % | - |  |
| 1480 | x15_y-6 | river-forest | 1.248 | 0.72 | 4,4 | 96.2 % | 37.5 % | 0.0 % | 0.0 % | 0.0 % | - | 95.3 % | 0.0 % | - |  |
| 1481 | x-42_y-15 | outer | 1.247 | 0.51 | 4,0 | 98.9 % | 30.0 % | 0.0 % | 0.3 % | 0.0 % | - | 98.0 % | 0.0 % | - |  |
| 1482 | x-20_y-17 | outer | 1.247 | 0.63 | 4,4 | 99.3 % | 37.2 % | 0.0 % | 2.0 % | 0.0 % | 0.38/0.54 | 97.7 % | 7.4 % | - |  |
| 1483 | x-32_y-9 | outer | 1.247 | 0.57 | 12,0 | 98.1 % | 32.3 % | 0.0 % | 0.6 % | 0.0 % | - | 98.1 % | 0.0 % | - |  |
| 1484 | x-8_y-1 | sonhos-boca | 1.246 | 0.67 | 0,-8 | 98.7 % | 29.0 % | 0.0 % | 0.0 % | 0.0 % | - | 99.0 % | 0.0 % | - |  |
| 1485 | x-44_y-10 | outer | 1.245 | 0.55 | 4,4 | 98.1 % | 31.5 % | 0.0 % | 0.1 % | 0.0 % | 0.60/0.60 | 98.0 % | 0.4 % | - |  |
| 1486 | x-2_y-5 | river-forest | 1.245 | 0.75 | 4,4 | 35.4 % | 43.8 % | 0.0 % | 0.3 % | 0.0 % | - | 25.5 % | 0.0 % | - |  |
| 1487 | x-21_y-16 | outer | 1.245 | 0.63 | 8,8 | 98.3 % | 39.9 % | 0.0 % | 1.4 % | 0.0 % | 0.32/0.47 | 97.1 % | 4.2 % | - |  |
| 1488 | x-20_y-11 | outer | 1.244 | 0.64 | 0,-4 | 99.1 % | 29.2 % | 0.0 % | 0.1 % | 0.0 % | - | 98.3 % | 0.3 % | - |  |
| 1489 | x-38_y-11 | outer | 1.244 | 0.53 | 8,4 | 98.7 % | 30.9 % | 0.0 % | 0.6 % | 0.0 % | - | 98.6 % | 0.0 % | - |  |
| 1490 | x-49_y0 | south-strip | 1.244 | 0.74 | 4,4 | 98.6 % | 42.9 % | 0.0 % | 1.8 % | 0.0 % | 0.78/0.93 | 94.5 % | 3.8 % | - |  |
| 1491 | x-47_y-10 | outer | 1.244 | 0.80 | 4,4 | 99.7 % | 33.6 % | 0.0 % | 0.1 % | 0.0 % | 0.35/0.49 | 99.7 % | 0.1 % | - |  |
| 1492 | x-46_y-8 | outer | 1.243 | 0.67 | 4,4 | 97.3 % | 35.5 % | 0.1 % | 0.3 % | 0.0 % | 0.57/0.42 | 95.8 % | 1.6 % | - |  |
| 1493 | x-53_y-1 | south-strip | 1.243 | 0.80 | 4,4 | 99.9 % | 37.8 % | 0.0 % | 0.9 % | 0.0 % | 0.71/0.93 | 99.0 % | 3.6 % | - |  |
| 1494 | x-45_y-7 | outer | 1.243 | 0.57 | 8,8 | 98.5 % | 30.6 % | 0.0 % | 0.4 % | 0.0 % | 0.79/0.52 | 98.0 % | 1.7 % | - |  |
| 1495 | x22_y-4 | river-forest | 1.243 | 0.71 | 4,4 | 96.4 % | 36.1 % | 0.0 % | 0.0 % | 0.0 % | - | 96.8 % | 0.0 % | - |  |
| 1496 | x-24_y1 | inner-ring | 1.243 | 0.61 | 8,8 | 90.7 % | 35.7 % | 0.0 % | 2.8 % | 0.0 % | 0.85/0.89 | 87.6 % | 57.6 % | - |  |
| 1497 | x-38_y-2 | inner-ring | 1.243 | 0.78 | 4,4 | 99.0 % | 37.6 % | 0.0 % | 0.5 % | 0.0 % | 0.55/0.76 | 94.7 % | 13.7 % | - |  |
| 1498 | x-20_y-5 | inner-ring | 1.242 | 0.47 | 0,-4 | 97.1 % | 40.8 % | 0.1 % | 0.3 % | 0.0 % | 0.85/0.79 | 97.5 % | 0.6 % | - |  |
| 1499 | x-36_y-6 | outer | 1.242 | 0.54 | 0,-4 | 97.0 % | 35.8 % | 0.0 % | 0.1 % | 0.0 % | - | 96.3 % | 0.0 % | - |  |
| 1500 | x-3_y-3 | river-forest | 1.242 | 0.82 | 0,-4 | 46.3 % | 37.0 % | 0.0 % | 0.4 % | 0.0 % | - | 25.8 % | 0.1 % | - |  |
| 1501 | x-27_y-5 | river-forest | 1.241 | 0.75 | 0,-4 | 96.9 % | 35.8 % | 0.0 % | 0.0 % | 0.0 % | - | 96.3 % | 0.0 % | - |  |
| 1502 | x-37_y0 | inner-ring | 1.241 | 0.69 | 4,4 | 97.7 % | 45.2 % | 0.0 % | 2.9 % | 0.0 % | 0.71/0.81 | 92.4 % | 7.7 % | - |  |
| 1503 | x-53_y1 | south-strip | 1.241 | 0.75 | 4,4 | 98.7 % | 43.8 % | 0.0 % | 0.4 % | 0.0 % | 0.61/0.89 | 97.9 % | 2.6 % | - |  |
| 1504 | x-42_y-12 | outer | 1.240 | 0.72 | 4,4 | 99.0 % | 28.9 % | 0.0 % | 0.0 % | 0.0 % | 0.22/0.28 | 98.5 % | 1.1 % | - |  |
| 1505 | x-31_y-1 | inner-ring | 1.240 | 0.74 | 4,4 | 96.3 % | 44.4 % | 0.0 % | 0.5 % | 0.0 % | 0.66/0.96 | 96.5 % | 17.3 % | - |  |
| 1506 | x-26_y-12 | outer | 1.240 | 0.60 | 8,4 | 97.3 % | 35.5 % | 0.0 % | 0.0 % | 0.0 % | - | 95.9 % | 0.0 % | - |  |
| 1507 | x-14_y-11 | outer | 1.240 | 0.59 | 0,-4 | 97.5 % | 34.0 % | 0.0 % | 0.1 % | 0.0 % | - | 97.2 % | 0.2 % | - |  |
| 1508 | x-46_y-3 | south-strip | 1.240 | 0.80 | 4,4 | 98.7 % | 39.1 % | 0.0 % | 1.4 % | 0.0 % | 0.69/0.86 | 95.9 % | 10.2 % | - |  |
| 1509 | x11_y-12 | outer | 1.239 | 0.59 | 4,4 | 98.7 % | 31.9 % | 0.0 % | 0.6 % | 0.0 % | - | 97.5 % | 1.1 % | - |  |
| 1510 | x-43_y-10 | outer | 1.239 | 0.68 | 4,4 | 99.4 % | 33.9 % | 0.0 % | 0.1 % | 0.0 % | 0.57/0.72 | 99.5 % | 3.4 % | - |  |
| 1511 | x-3_y0 | centro | 1.238 | 0.85 | 4,4 | 97.4 % | 49.3 % | 0.0 % | 1.0 % | 0.0 % | 0.77/0.88 | 85.2 % | 8.9 % | - |  |
| 1512 | x-36_y-13 | outer | 1.238 | 0.55 | 0,-4 | 99.7 % | 29.0 % | 0.0 % | 1.0 % | 0.0 % | - | 99.8 % | 0.0 % | - |  |
| 1513 | x6_y-14 | river-forest | 1.238 | 0.81 | 0,0 | 97.5 % | 34.4 % | 0.0 % | 0.0 % | 0.0 % | - | 96.8 % | 0.1 % | - |  |
| 1514 | x-10_y-8 | outer | 1.237 | 0.82 | 4,4 | 98.6 % | 36.8 % | 0.0 % | 1.9 % | 0.0 % | 0.74/0.84 | 97.0 % | 8.6 % | - |  |
| 1515 | x4_y-13 | outer | 1.235 | 0.66 | 4,4 | 97.7 % | 33.0 % | 0.0 % | 0.5 % | 0.0 % | - | 97.8 % | 2.6 % | - |  |
| 1516 | x-30_y-15 | outer | 1.235 | 0.48 | 4,4 | 100.0 % | 36.7 % | 0.0 % | 0.4 % | 0.0 % | 0.43/0.58 | 100.0 % | 2.4 % | - |  |
| 1517 | x-4_y-8 | river-forest | 1.235 | 0.81 | 4,4 | 98.8 % | 29.9 % | 0.0 % | 0.0 % | 0.0 % | - | 99.0 % | 0.0 % | - |  |
| 1518 | x-46_y-2 | south-strip | 1.235 | 0.79 | 4,4 | 99.3 % | 33.1 % | 0.0 % | 0.5 % | 0.0 % | 0.68/0.82 | 99.2 % | 7.5 % | - |  |
| 1519 | x3_y-14 | river-forest | 1.234 | 0.62 | 8,4 | 97.2 % | 35.4 % | 0.0 % | 0.3 % | 0.0 % | - | 96.4 % | 1.8 % | - |  |
| 1520 | x-43_y-3 | south-strip | 1.234 | 0.87 | 4,4 | 97.9 % | 43.1 % | 0.0 % | 1.0 % | 0.0 % | 0.70/0.87 | 96.2 % | 4.5 % | - |  |
| 1521 | x-9_y-2 | sonhos-boca | 1.234 | 0.86 | 0,0 | 97.4 % | 35.7 % | 0.0 % | 0.0 % | 0.0 % | 0.87/0.86 | 96.1 % | 0.1 % | - |  |
| 1522 | x-34_y-1 | inner-ring | 1.233 | 0.72 | 4,4 | 96.6 % | 45.0 % | 0.0 % | 0.1 % | 0.0 % | 0.75/0.83 | 90.1 % | 5.5 % | - |  |
| 1523 | x-13_y-10 | river-forest | 1.232 | 0.73 | 0,-4 | 99.0 % | 29.8 % | 0.0 % | 0.0 % | 0.0 % | - | 98.9 % | 0.1 % | - |  |
| 1524 | x-16_y-13 | outer | 1.232 | 0.84 | 4,4 | 99.6 % | 33.4 % | 0.0 % | 0.5 % | 0.0 % | 0.61/0.76 | 99.6 % | 5.8 % | - |  |
| 1525 | x-19_y-17 | outer | 1.232 | 0.60 | 4,4 | 99.9 % | 35.0 % | 0.0 % | 1.7 % | 0.0 % | 0.26/0.41 | 99.5 % | 7.3 % | - |  |
| 1526 | x-23_y-8 | outer | 1.232 | 0.45 | 8,-4 | 99.9 % | 37.1 % | 0.0 % | 0.0 % | 0.0 % | - | 99.7 % | 0.0 % | - |  |
| 1527 | x3_y-17 | river-forest | 1.232 | 0.64 | 4,0 | 99.9 % | 27.7 % | 0.0 % | 0.3 % | 0.0 % | - | 99.8 % | 0.1 % | - |  |
| 1528 | x-30_y-14 | outer | 1.232 | 0.64 | 4,4 | 99.6 % | 35.8 % | 0.0 % | 0.1 % | 0.0 % | 0.50/0.65 | 99.4 % | 0.1 % | - |  |
| 1529 | x-40_y-8 | outer | 1.231 | 0.69 | 4,4 | 99.1 % | 33.0 % | 0.1 % | 0.6 % | 0.0 % | 0.41/0.34 | 96.7 % | 1.6 % | - |  |
| 1530 | x-36_y-9 | outer | 1.230 | 0.55 | 0,-4 | 97.1 % | 35.8 % | 0.0 % | 0.0 % | 0.0 % | - | 96.9 % | 0.1 % | - |  |
| 1531 | x-51_y-6 | outer | 1.230 | 0.63 | 0,-4 | 98.7 % | 31.4 % | 0.0 % | 0.1 % | 0.0 % | - | 98.5 % | 0.0 % | - |  |
| 1532 | x32_y-7 | outer | 1.230 | 0.81 | 0,-4 | 99.7 % | 28.3 % | 0.0 % | 0.1 % | 0.0 % | - | 99.6 % | 0.0 % | - |  |
| 1533 | x-39_y-9 | outer | 1.230 | 0.73 | 0,-4 | 97.4 % | 34.8 % | 0.0 % | 0.0 % | 0.0 % | 0.63/0.55 | 96.9 % | 1.1 % | - |  |
| 1534 | x15_y-17 | outer | 1.229 | 0.79 | 4,4 | 99.6 % | 39.3 % | 0.0 % | 5.4 % | 0.0 % | 0.43/0.83 | 98.6 % | 40.9 % | - |  |
| 1535 | x-45_y-12 | outer | 1.229 | 0.59 | 4,4 | 98.5 % | 32.6 % | 0.0 % | 0.4 % | 0.0 % | 0.61/0.60 | 97.8 % | 0.9 % | - |  |
| 1536 | x-23_y-7 | outer | 1.229 | 0.42 | 12,0 | 99.3 % | 44.8 % | 0.0 % | 0.0 % | 0.0 % | - | 99.3 % | 0.0 % | - |  |
| 1537 | x-7_y-12 | outer | 1.229 | 0.69 | 4,4 | 99.6 % | 34.7 % | 0.1 % | 0.3 % | 0.0 % | 0.34/0.49 | 99.4 % | 4.8 % | - |  |
| 1538 | x-22_y-14 | outer | 1.229 | 0.67 | 8,8 | 99.6 % | 35.3 % | 0.0 % | 0.6 % | 0.0 % | 0.51/0.67 | 100.0 % | 4.1 % | - |  |
| 1539 | x-40_y-6 | outer | 1.229 | 0.63 | 4,4 | 98.0 % | 34.3 % | 0.0 % | 0.9 % | 0.0 % | 0.56/0.53 | 97.3 % | 2.6 % | - |  |
| 1540 | x-24_y-17 | outer | 1.228 | 0.80 | 4,4 | 99.0 % | 37.1 % | 0.0 % | 0.0 % | 0.0 % | 0.49/0.67 | 98.5 % | 5.0 % | - |  |
| 1541 | x-32_y-13 | outer | 1.228 | 0.60 | 4,4 | 99.0 % | 37.3 % | 0.0 % | 1.1 % | 0.0 % | 0.49/0.62 | 99.0 % | 3.1 % | - |  |
| 1542 | x-44_y-9 | outer | 1.228 | 0.65 | 4,4 | 99.6 % | 32.3 % | 0.0 % | 0.0 % | 0.0 % | 0.60/0.66 | 98.6 % | 0.6 % | - |  |
| 1543 | x-2_y-6 | river-forest | 1.228 | 0.71 | 4,0 | 45.4 % | 39.1 % | 0.1 % | 0.0 % | 0.0 % | - | 27.7 % | 0.0 % | - |  |
| 1544 | x-20_y-16 | outer | 1.228 | 0.59 | 8,4 | 98.2 % | 37.6 % | 0.0 % | 0.9 % | 0.0 % | 0.40/0.51 | 96.3 % | 8.8 % | - |  |
| 1545 | x-4_y-7 | river-forest | 1.228 | 0.69 | 8,4 | 99.7 % | 28.9 % | 0.0 % | 0.4 % | 0.0 % | - | 99.7 % | 0.0 % | - |  |
| 1546 | x1_y-17 | outer | 1.227 | 0.61 | 0,-4 | 100.0 % | 28.1 % | 0.0 % | 0.4 % | 0.0 % | - | 100.0 % | 0.0 % | - |  |
| 1547 | x-26_y-2 | inner-ring | 1.226 | 0.72 | 0,4 | 97.9 % | 43.6 % | 0.0 % | 4.0 % | 0.0 % | 0.88/0.92 | 91.4 % | 13.2 % | - |  |
| 1548 | x-56_y1 | south-strip | 1.226 | 0.79 | 4,4 | 97.5 % | 43.7 % | 0.0 % | 1.4 % | 0.0 % | 0.78/0.92 | 92.9 % | 11.6 % | - |  |
| 1549 | x-42_y-1 | inner-ring | 1.225 | 0.76 | 4,4 | 98.6 % | 37.5 % | 0.0 % | 0.8 % | 0.0 % | 0.63/0.78 | 95.4 % | 13.1 % | - |  |
| 1550 | x-32_y-8 | outer | 1.225 | 0.66 | 4,4 | 96.4 % | 37.8 % | 0.0 % | 0.1 % | 0.0 % | 0.58/0.54 | 96.6 % | 1.1 % | - |  |
| 1551 | x-14_y-9 | river-forest | 1.225 | 0.74 | 4,4 | 97.1 % | 39.7 % | 0.0 % | 1.0 % | 0.0 % | 0.76/0.68 | 93.8 % | 3.7 % | - |  |
| 1552 | x-55_y1 | south-strip | 1.225 | 0.83 | 4,4 | 97.5 % | 43.6 % | 0.0 % | 0.6 % | 0.0 % | 0.75/0.89 | 95.2 % | 3.9 % | - |  |
| 1553 | x-16_y-3 | inner-ring | 1.224 | 0.79 | 4,4 | 94.1 % | 42.7 % | 0.0 % | 1.7 % | 0.0 % | 0.96/0.97 | 84.1 % | 33.5 % | - |  |
| 1554 | x0_y-6 | outer | 1.224 | 0.75 | 0,-4 | 100.0 % | 27.6 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | 0.0 % | - |  |
| 1555 | x-3_y-10 | river-forest | 1.223 | 0.74 | 0,-4 | 99.4 % | 29.4 % | 0.0 % | 0.0 % | 0.0 % | - | 99.5 % | 0.0 % | - |  |
| 1556 | x-39_y-12 | outer | 1.223 | 0.54 | 0,-8 | 99.3 % | 29.8 % | 0.0 % | 0.0 % | 0.0 % | - | 99.3 % | 0.0 % | - |  |
| 1557 | x-35_y-3 | inner-ring | 1.222 | 0.82 | 4,4 | 97.6 % | 45.1 % | 0.0 % | 0.8 % | 0.0 % | 0.74/0.85 | 90.7 % | 8.2 % | - |  |
| 1558 | x-39_y-6 | outer | 1.222 | 0.68 | 4,4 | 97.6 % | 35.5 % | 0.0 % | 0.1 % | 0.0 % | 0.56/0.59 | 96.8 % | 4.5 % | - |  |
| 1559 | x-41_y-11 | outer | 1.222 | 0.76 | 4,4 | 99.5 % | 29.9 % | 0.0 % | 0.1 % | 0.0 % | - | 99.1 % | 0.2 % | - |  |
| 1560 | x-6_y-4 | sonhos-boca | 1.221 | 0.68 | 0,-4 | 99.6 % | 29.3 % | 0.0 % | 0.1 % | 0.0 % | 0.72/0.67 | 99.4 % | 0.6 % | - |  |
| 1561 | x26_y-9 | outer | 1.220 | 0.57 | 4,4 | 98.4 % | 35.1 % | 0.0 % | 1.0 % | 0.0 % | - | 98.0 % | 0.2 % | - |  |
| 1562 | x40_y-1 | inner-ring | 1.220 | 0.80 | 4,4 | 98.1 % | 47.1 % | 0.0 % | 3.4 % | 0.0 % | 0.81/0.94 | 94.8 % | 6.2 % | - |  |
| 1563 | x-32_y-4 | inner-ring | 1.220 | 0.80 | 4,4 | 96.3 % | 41.6 % | 0.0 % | 0.6 % | 0.0 % | 0.58/0.75 | 87.8 % | 31.8 % | - |  |
| 1564 | x25_y-2 | river-forest | 1.219 | 0.75 | 4,4 | 97.8 % | 44.7 % | 0.0 % | 0.9 % | 0.0 % | 0.76/0.84 | 93.2 % | 0.6 % | - |  |
| 1565 | x-38_y-13 | outer | 1.219 | 0.68 | 0,-4 | 98.7 % | 32.6 % | 0.0 % | 0.0 % | 0.0 % | - | 98.1 % | 0.0 % | - |  |
| 1566 | x-39_y-11 | outer | 1.219 | 0.57 | 0,-4 | 99.6 % | 29.6 % | 0.0 % | 0.0 % | 0.0 % | - | 99.3 % | 0.0 % | - |  |
| 1567 | x-18_y-12 | outer | 1.219 | 0.84 | 4,4 | 99.9 % | 36.4 % | 0.0 % | 1.9 % | 0.0 % | 0.67/0.83 | 99.6 % | 8.2 % | - |  |
| 1568 | x-38_y-7 | outer | 1.219 | 0.63 | 4,4 | 99.0 % | 36.6 % | 0.0 % | 0.1 % | 0.0 % | 0.49/0.60 | 98.4 % | 1.9 % | - |  |
| 1569 | x-11_y-3 | inner-ring | 1.218 | 0.79 | 0,8 | 98.4 % | 40.4 % | 0.0 % | 2.7 % | 0.0 % | 0.86/0.97 | 97.1 % | 9.0 % | - |  |
| 1570 | x-31_y-8 | outer | 1.218 | 0.80 | 0,-4 | 99.2 % | 30.7 % | 0.0 % | 0.0 % | 0.0 % | - | 99.1 % | 0.0 % | - |  |
| 1571 | x9_y-6 | outer | 1.218 | 0.88 | 4,4 | 99.7 % | 33.6 % | 0.0 % | 0.8 % | 0.0 % | 0.75/0.89 | 99.8 % | 7.6 % | - |  |
| 1572 | x-12_y-16 | outer | 1.218 | 0.75 | 4,4 | 99.9 % | 36.8 % | 0.0 % | 0.6 % | 0.0 % | 0.36/0.52 | 100.0 % | 1.6 % | - |  |
| 1573 | x-8_y-12 | outer | 1.217 | 0.66 | 0,-4 | 98.6 % | 33.6 % | 0.0 % | 0.0 % | 0.0 % | 0.44/0.45 | 98.0 % | 0.6 % | - |  |
| 1574 | x-27_y-2 | inner-ring | 1.217 | 0.75 | 4,4 | 97.5 % | 41.2 % | 0.0 % | 2.8 % | 0.0 % | 0.67/0.77 | 90.9 % | 23.0 % | - |  |
| 1575 | x11_y-3 | inner-ring | 1.217 | 0.81 | 4,4 | 99.0 % | 34.9 % | 0.0 % | 0.3 % | 0.0 % | 0.77/0.87 | 98.1 % | 6.6 % | - |  |
| 1576 | x-17_y-8 | river-forest | 1.216 | 0.78 | 4,4 | 98.6 % | 38.3 % | 0.0 % | 1.1 % | 0.0 % | 0.74/0.91 | 96.9 % | 13.6 % | - |  |
| 1577 | x-16_y-15 | outer | 1.215 | 0.67 | 4,4 | 99.0 % | 39.3 % | 0.0 % | 2.4 % | 0.0 % | 0.48/0.61 | 97.9 % | 8.9 % | - |  |
| 1578 | x-47_y0 | south-strip | 1.215 | 0.82 | 4,4 | 98.5 % | 40.6 % | 0.0 % | 0.9 % | 0.0 % | 0.89/0.96 | 95.4 % | 1.9 % | - |  |
| 1579 | x-23_y-14 | outer | 1.215 | 0.57 | 4,8 | 99.3 % | 38.3 % | 0.0 % | 1.3 % | 0.0 % | 0.60/0.71 | 98.5 % | 2.3 % | - |  |
| 1580 | x-47_y-7 | outer | 1.214 | 0.68 | 4,4 | 98.8 % | 32.7 % | 0.1 % | 0.0 % | 0.0 % | - | 98.6 % | 0.4 % | - |  |
| 1581 | x-48_y-11 | outer | 1.214 | 0.77 | 0,-4 | 99.0 % | 32.0 % | 0.0 % | 0.0 % | 0.0 % | - | 98.6 % | 0.0 % | - |  |
| 1582 | x-41_y-9 | outer | 1.214 | 0.74 | 4,4 | 98.7 % | 34.0 % | 0.0 % | 0.1 % | 0.0 % | 0.35/0.38 | 98.0 % | 2.2 % | - |  |
| 1583 | x11_y-6 | outer | 1.213 | 0.81 | 4,4 | 99.3 % | 36.2 % | 0.0 % | 0.6 % | 0.0 % | 0.67/0.85 | 98.8 % | 11.1 % | - |  |
| 1584 | x2_y-10 | river-forest | 1.213 | 0.82 | 4,4 | 98.5 % | 39.1 % | 0.0 % | 0.6 % | 0.0 % | 0.67/0.77 | 96.4 % | 4.4 % | - |  |
| 1585 | x-48_y-3 | south-strip | 1.213 | 0.80 | 4,4 | 99.9 % | 38.9 % | 0.0 % | 1.3 % | 0.0 % | 0.66/0.85 | 100.0 % | 4.3 % | - |  |
| 1586 | x-2_y-14 | outer | 1.212 | 0.61 | 8,4 | 99.4 % | 35.4 % | 0.0 % | 0.4 % | 0.0 % | 0.56/0.64 | 98.9 % | 0.8 % | - |  |
| 1587 | x2_y-17 | river-forest | 1.211 | 0.65 | 0,-4 | 99.9 % | 31.2 % | 0.0 % | 1.0 % | 0.0 % | - | 99.9 % | 0.0 % | - |  |
| 1588 | x-29_y-14 | outer | 1.211 | 0.54 | 4,4 | 99.9 % | 37.6 % | 0.0 % | 0.0 % | 0.0 % | 0.47/0.64 | 100.0 % | 0.0 % | - |  |
| 1589 | x-23_y-2 | inner-ring | 1.210 | 0.81 | 4,4 | 98.0 % | 42.9 % | 0.0 % | 3.4 % | 0.0 % | 0.92/0.97 | 92.9 % | 13.9 % | - |  |
| 1590 | x-51_y1 | south-strip | 1.210 | 0.72 | 4,4 | 98.3 % | 47.8 % | 0.0 % | 1.0 % | 0.0 % | 0.72/0.95 | 97.2 % | 2.3 % | - |  |
| 1591 | x-13_y-8 | inner-ring | 1.209 | 0.76 | 4,4 | 98.2 % | 44.5 % | 0.0 % | 2.0 % | 0.0 % | 0.72/0.85 | 96.3 % | 4.8 % | - |  |
| 1592 | x-27_y-15 | outer | 1.208 | 0.50 | 8,8 | 96.8 % | 41.8 % | 0.0 % | 0.0 % | 0.0 % | 0.57/0.63 | 97.0 % | 0.5 % | - |  |
| 1593 | x-41_y1 | inner-ring | 1.208 | 0.77 | 4,4 | 96.5 % | 52.4 % | 0.0 % | 0.6 % | 0.0 % | 0.42/0.88 | 97.4 % | 20.9 % | - |  |
| 1594 | x4_y-7 | inner-ring | 1.208 | 0.82 | 4,4 | 98.4 % | 38.7 % | 0.0 % | 0.6 % | 0.0 % | 0.68/0.84 | 96.6 % | 13.1 % | - |  |
| 1595 | x22_y-3 | river-forest | 1.208 | 0.67 | 0,-4 | 98.2 % | 34.3 % | 0.0 % | 0.0 % | 0.0 % | - | 98.5 % | 0.0 % | - |  |
| 1596 | x37_y-1 | inner-ring | 1.208 | 0.81 | 4,4 | 99.0 % | 41.7 % | 0.0 % | 0.3 % | 0.0 % | 0.72/0.86 | 95.9 % | 2.9 % | - |  |
| 1597 | x16_y-9 | outer | 1.207 | 0.85 | 0,-4 | 99.0 % | 32.0 % | 0.0 % | 0.0 % | 0.0 % | - | 99.3 % | 0.0 % | - |  |
| 1598 | x-15_y-17 | outer | 1.206 | 0.70 | 4,4 | 97.8 % | 37.3 % | 0.1 % | 0.0 % | 0.0 % | 0.35/0.42 | 96.0 % | 9.2 % | - |  |
| 1599 | x-33_y-4 | inner-ring | 1.205 | 0.79 | 0,4 | 98.3 % | 40.3 % | 0.0 % | 0.8 % | 0.0 % | 0.57/0.82 | 97.5 % | 18.0 % | - |  |
| 1600 | x-36_y-7 | outer | 1.205 | 0.66 | 4,0 | 98.5 % | 34.1 % | 0.0 % | 0.0 % | 0.0 % | - | 98.4 % | 0.0 % | - |  |
| 1601 | x24_y-2 | river-forest | 1.205 | 0.79 | -4,0 | 98.9 % | 33.7 % | 0.0 % | 0.0 % | 0.0 % | - | 98.0 % | 0.0 % | - |  |
| 1602 | x-13_y-5 | inner-ring | 1.205 | 0.69 | 4,4 | 95.8 % | 44.5 % | 0.0 % | 0.5 % | 0.0 % | 0.83/0.92 | 93.4 % | 11.1 % | - |  |
| 1603 | x4_y-8 | inner-ring | 1.204 | 0.83 | 4,4 | 99.9 % | 30.7 % | 0.0 % | 0.3 % | 0.0 % | 0.75/0.79 | 98.6 % | 6.1 % | - |  |
| 1604 | x7_y0 | inner-ring | 1.204 | 0.77 | 4,4 | 97.1 % | 49.4 % | 0.0 % | 0.8 % | 0.0 % | 0.79/0.89 | 91.0 % | 3.0 % | - |  |
| 1605 | x-26_y-9 | outer | 1.204 | 0.58 | 0,-4 | 97.3 % | 37.3 % | 0.0 % | 0.0 % | 0.0 % | - | 97.7 % | 0.1 % | - |  |
| 1606 | x37_y1 | inner-ring | 1.204 | 0.31 | 16,24 | 34.7 % | 13.0 % | 0.0 % | 40.1 % | 0.0 % | 0.45/0.78 | 41.6 % | 8.8 % | - |  |
| 1607 | x-40_y-14 | outer | 1.203 | 0.78 | 0,-4 | 100.0 % | 29.9 % | 0.0 % | 0.0 % | 0.0 % | - | 99.8 % | 0.0 % | - |  |
| 1608 | x15_y-8 | outer | 1.203 | 0.74 | 4,4 | 98.0 % | 35.6 % | 0.0 % | 0.0 % | 0.0 % | - | 98.1 % | 0.0 % | - |  |
| 1609 | x-54_y1 | south-strip | 1.203 | 0.75 | 4,4 | 99.3 % | 44.9 % | 0.0 % | 2.7 % | 0.0 % | 0.72/0.90 | 98.0 % | 5.2 % | - |  |
| 1610 | x-19_y-13 | outer | 1.202 | 0.78 | 4,4 | 98.0 % | 41.4 % | 0.0 % | 0.6 % | 0.0 % | 0.45/0.74 | 94.9 % | 25.9 % | - |  |
| 1611 | x14_y-17 | outer | 1.202 | 0.74 | 8,4 | 99.5 % | 38.2 % | 0.0 % | 3.4 % | 0.0 % | 0.40/0.74 | 98.8 % | 35.8 % | - |  |
| 1612 | x-5_y-14 | outer | 1.202 | 0.72 | 4,4 | 94.2 % | 44.8 % | 0.0 % | 0.3 % | 0.0 % | 0.02/0.33 | 92.4 % | 40.4 % | roads |  |
| 1613 | x13_y-8 | outer | 1.202 | 0.76 | 4,4 | 99.6 % | 40.6 % | 0.0 % | 0.6 % | 0.0 % | 0.61/0.78 | 99.4 % | 1.6 % | - |  |
| 1614 | x8_y-2 | inner-ring | 1.202 | 0.87 | 4,4 | 98.4 % | 42.8 % | 0.0 % | 0.5 % | 0.0 % | 0.73/0.86 | 95.5 % | 4.8 % | - |  |
| 1615 | x-22_y-12 | outer | 1.202 | 0.63 | 0,-4 | 99.3 % | 34.4 % | 0.0 % | 1.3 % | 0.0 % | - | 99.0 % | 0.8 % | - |  |
| 1616 | x24_y-6 | outer | 1.202 | 0.72 | 0,-4 | 98.8 % | 34.8 % | 0.0 % | 0.1 % | 0.0 % | - | 97.7 % | 0.0 % | - |  |
| 1617 | x-39_y-15 | outer | 1.201 | 0.69 | 4,4 | 98.3 % | 35.7 % | 0.0 % | 0.0 % | 0.0 % | - | 97.6 % | 0.0 % | - |  |
| 1618 | x-44_y-12 | outer | 1.200 | 0.68 | 4,4 | 99.6 % | 31.5 % | 0.1 % | 0.5 % | 0.0 % | 0.49/0.49 | 99.6 % | 2.4 % | - |  |
| 1619 | x-19_y-6 | river-forest | 1.200 | 0.75 | 4,4 | 99.6 % | 37.0 % | 0.0 % | 2.0 % | 0.0 % | 0.57/0.79 | 97.1 % | 23.1 % | - |  |
| 1620 | x-2_y-2 | centro | 1.200 | 0.82 | 8,8 | 54.2 % | 49.8 % | 0.0 % | 0.9 % | 0.0 % | 0.84/0.90 | 26.9 % | 12.4 % | - |  |
| 1621 | x-44_y-7 | outer | 1.199 | 0.70 | 0,-4 | 99.7 % | 31.4 % | 0.0 % | 0.3 % | 0.0 % | - | 99.6 % | 0.4 % | - |  |
| 1622 | x-45_y-2 | south-strip | 1.199 | 0.70 | 4,4 | 98.9 % | 42.1 % | 0.0 % | 2.8 % | 0.0 % | 0.71/0.76 | 94.4 % | 7.7 % | - |  |
| 1623 | x-28_y-14 | outer | 1.199 | 0.60 | 8,4 | 99.9 % | 35.5 % | 0.0 % | 0.0 % | 0.0 % | 0.55/0.65 | 99.7 % | 0.0 % | - |  |
| 1624 | x-45_y1 | south-strip | 1.199 | 0.75 | 4,4 | 99.3 % | 39.9 % | 0.0 % | 1.9 % | 0.0 % | 0.79/0.93 | 98.5 % | 7.8 % | - |  |
| 1625 | x-22_y-16 | outer | 1.198 | 0.76 | 4,4 | 99.5 % | 37.2 % | 0.0 % | 0.4 % | 0.0 % | 0.22/0.33 | 99.2 % | 2.2 % | - |  |
| 1626 | x-41_y-3 | inner-ring | 1.198 | 0.89 | 4,4 | 100.0 % | 40.6 % | 0.0 % | 2.5 % | 0.0 % | 0.73/0.90 | 99.2 % | 8.0 % | - |  |
| 1627 | x-43_y-7 | outer | 1.197 | 0.74 | 0,-4 | 98.9 % | 33.5 % | 0.0 % | 0.0 % | 0.0 % | 0.00/0.85 | 98.8 % | 0.4 % | - |  |
| 1628 | x-48_y-10 | outer | 1.197 | 0.74 | 4,4 | 99.4 % | 33.2 % | 0.0 % | 0.0 % | 0.0 % | 0.39/0.42 | 99.5 % | 0.0 % | - |  |
| 1629 | x-33_y-7 | outer | 1.196 | 0.62 | 4,4 | 99.5 % | 33.1 % | 0.0 % | 1.0 % | 0.0 % | 0.59/0.66 | 99.3 % | 8.8 % | - |  |
| 1630 | x-21_y1 | inner-ring | 1.196 | 0.77 | 4,8 | 94.8 % | 33.7 % | 0.0 % | 0.9 % | 0.0 % | 0.82/0.89 | 96.3 % | 32.3 % | - |  |
| 1631 | x-42_y-8 | outer | 1.196 | 0.69 | 8,4 | 99.4 % | 35.3 % | 0.1 % | 0.4 % | 0.0 % | 0.52/0.56 | 98.9 % | 2.3 % | - |  |
| 1632 | x-20_y-15 | outer | 1.196 | 0.74 | 4,4 | 99.6 % | 35.7 % | 0.0 % | 0.4 % | 0.0 % | 0.35/0.49 | 99.5 % | 7.8 % | - |  |
| 1633 | x-44_y-11 | outer | 1.195 | 0.58 | 4,4 | 99.6 % | 32.4 % | 0.0 % | 0.4 % | 0.0 % | 0.66/0.40 | 99.2 % | 0.9 % | - |  |
| 1634 | x-18_y-6 | river-forest | 1.195 | 0.75 | 4,4 | 98.3 % | 35.6 % | 0.0 % | 1.8 % | 0.0 % | 0.80/0.85 | 93.2 % | 22.6 % | - |  |
| 1635 | x41_y-1 | inner-ring | 1.194 | 0.85 | 4,4 | 98.0 % | 48.5 % | 0.0 % | 2.4 % | 0.0 % | 0.85/0.95 | 91.9 % | 7.5 % | - |  |
| 1636 | x-41_y-10 | outer | 1.192 | 0.65 | 4,4 | 99.4 % | 32.5 % | 0.0 % | 0.1 % | 0.0 % | 0.93/0.50 | 99.6 % | 0.3 % | - |  |
| 1637 | x18_y-6 | outer | 1.192 | 0.53 | 0,0 | 97.5 % | 38.8 % | 0.0 % | 0.0 % | 0.0 % | - | 97.0 % | 0.0 % | - |  |
| 1638 | x-9_y-1 | sonhos-boca | 1.192 | 0.68 | 4,4 | 99.4 % | 32.9 % | 0.0 % | 0.1 % | 0.0 % | - | 99.4 % | 0.0 % | - |  |
| 1639 | x-23_y-16 | outer | 1.191 | 0.69 | 4,4 | 99.2 % | 33.3 % | 0.0 % | 0.1 % | 0.0 % | 0.74/0.09 | 98.7 % | 1.5 % | - |  |
| 1640 | x-28_y-5 | river-forest | 1.191 | 0.66 | 4,4 | 98.9 % | 33.8 % | 0.0 % | 0.0 % | 0.0 % | - | 99.3 % | 0.0 % | - |  |
| 1641 | x-41_y-14 | outer | 1.191 | 0.72 | 0,0 | 99.7 % | 31.7 % | 0.0 % | 0.0 % | 0.0 % | - | 99.8 % | 0.0 % | - |  |
| 1642 | x36_y-1 | inner-ring | 1.191 | 0.78 | 4,4 | 98.4 % | 45.0 % | 0.0 % | 0.8 % | 0.0 % | 0.72/0.87 | 96.9 % | 1.6 % | - |  |
| 1643 | x-56_y-2 | south-strip | 1.191 | 0.74 | 4,4 | 98.9 % | 46.4 % | 0.0 % | 1.7 % | 0.0 % | 0.70/0.94 | 99.3 % | 5.5 % | - |  |
| 1644 | x-22_y-8 | outer | 1.190 | 0.70 | 0,-4 | 98.3 % | 36.2 % | 0.0 % | 0.0 % | 0.0 % | - | 98.1 % | 0.1 % | - |  |
| 1645 | x-37_y-1 | inner-ring | 1.190 | 0.76 | 4,4 | 99.3 % | 47.0 % | 0.0 % | 1.4 % | 0.0 % | 0.61/0.91 | 99.5 % | 7.4 % | - |  |
| 1646 | x-37_y-14 | outer | 1.190 | 0.57 | 0,-4 | 98.8 % | 35.2 % | 0.0 % | 0.3 % | 0.0 % | - | 98.7 % | 0.0 % | - |  |
| 1647 | x-37_y-15 | outer | 1.190 | 0.79 | 0,-4 | 99.3 % | 33.1 % | 0.0 % | 0.0 % | 0.0 % | - | 99.3 % | 0.0 % | - |  |
| 1648 | x-18_y0 | inner-ring | 1.190 | 0.60 | 4,4 | 97.5 % | 44.6 % | 0.0 % | 1.0 % | 0.0 % | 0.55/0.86 | 98.0 % | 21.6 % | - |  |
| 1649 | x-43_y-17 | outer | 1.190 | 0.52 | 0,-8 | 99.7 % | 32.0 % | 0.0 % | 0.1 % | 0.0 % | - | 99.9 % | 0.0 % | - |  |
| 1650 | x-11_y-8 | river-forest | 1.189 | 0.78 | 4,4 | 98.9 % | 32.0 % | 0.0 % | 1.0 % | 0.0 % | 0.90/0.93 | 98.0 % | 14.3 % | - |  |
| 1651 | x-45_y2 | south-strip | 1.189 | 0.77 | 4,4 | 98.3 % | 32.2 % | 0.0 % | 1.7 % | 0.0 % | 0.83/0.97 | 96.9 % | 31.5 % | - |  |
| 1652 | x-27_y-9 | outer | 1.189 | 0.70 | 8,0 | 98.3 % | 36.2 % | 0.0 % | 0.0 % | 0.0 % | - | 98.3 % | 0.0 % | - |  |
| 1653 | x9_y-8 | outer | 1.189 | 0.88 | 4,4 | 99.6 % | 36.2 % | 0.0 % | 0.8 % | 0.0 % | 0.83/0.93 | 97.4 % | 9.1 % | - |  |
| 1654 | x-15_y-12 | outer | 1.189 | 0.73 | 4,4 | 99.5 % | 35.9 % | 0.0 % | 0.3 % | 0.0 % | 0.54/0.62 | 98.7 % | 4.6 % | - |  |
| 1655 | x34_y-2 | river-forest | 1.188 | 0.79 | 4,4 | 99.1 % | 45.8 % | 0.0 % | 0.0 % | 0.0 % | 0.61/0.82 | 96.7 % | 1.6 % | - |  |
| 1656 | x32_y-3 | river-forest | 1.188 | 0.72 | 4,4 | 98.5 % | 45.8 % | 0.0 % | 0.3 % | 0.0 % | 0.70/0.83 | 94.6 % | 1.7 % | - |  |
| 1657 | x-26_y-16 | outer | 1.188 | 0.71 | 4,4 | 97.6 % | 38.9 % | 0.1 % | 0.0 % | 0.0 % | - | 97.4 % | 0.5 % | - |  |
| 1658 | x-38_y-15 | outer | 1.187 | 0.70 | 0,-4 | 100.0 % | 31.3 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | 0.0 % | - |  |
| 1659 | x-46_y-7 | outer | 1.186 | 0.67 | 4,4 | 99.1 % | 34.7 % | 0.1 % | 0.3 % | 0.0 % | 0.54/0.41 | 98.8 % | 1.4 % | - |  |
| 1660 | x-38_y-4 | inner-ring | 1.186 | 0.81 | 8,4 | 99.6 % | 36.1 % | 0.0 % | 0.5 % | 0.0 % | 0.68/0.82 | 98.6 % | 10.4 % | - |  |
| 1661 | x-52_y-1 | south-strip | 1.186 | 0.84 | 4,4 | 99.9 % | 39.8 % | 0.0 % | 0.4 % | 0.0 % | 0.73/0.91 | 99.3 % | 4.8 % | - |  |
| 1662 | x-34_y-6 | outer | 1.185 | 0.60 | 4,0 | 94.9 % | 46.2 % | 0.1 % | 0.0 % | 0.0 % | 0.35/0.63 | 95.6 % | 0.9 % | - |  |
| 1663 | x12_y-3 | inner-ring | 1.185 | 0.85 | 4,4 | 99.0 % | 35.6 % | 0.0 % | 0.0 % | 0.0 % | 0.91/0.91 | 96.9 % | 2.4 % | - |  |
| 1664 | x11_y-16 | outer | 1.183 | 0.69 | 4,8 | 99.6 % | 41.2 % | 0.3 % | 9.8 % | 0.0 % | - | 98.8 % | 26.3 % | - |  |
| 1665 | x-39_y-16 | outer | 1.183 | 0.75 | 0,-4 | 98.9 % | 34.9 % | 0.0 % | 0.0 % | 0.0 % | - | 99.0 % | 0.0 % | - |  |
| 1666 | x-32_y0 | inner-ring | 1.183 | 0.81 | 4,4 | 98.5 % | 48.8 % | 0.0 % | 1.7 % | 0.0 % | 0.72/0.91 | 95.6 % | 5.7 % | - |  |
| 1667 | x-57_y-2 | south-strip | 1.183 | 0.71 | 4,4 | 99.4 % | 44.3 % | 0.0 % | 1.4 % | 0.0 % | 0.83/0.98 | 98.0 % | 2.2 % | - |  |
| 1668 | x-41_y-1 | inner-ring | 1.182 | 0.82 | 4,4 | 98.7 % | 44.0 % | 0.0 % | 0.8 % | 0.0 % | 0.56/0.78 | 96.4 % | 13.3 % | - |  |
| 1669 | x-46_y-9 | outer | 1.182 | 0.64 | 4,4 | 99.6 % | 33.7 % | 0.0 % | 0.5 % | 0.0 % | 0.66/0.44 | 99.1 % | 1.6 % | - |  |
| 1670 | x-19_y-5 | inner-ring | 1.181 | 0.82 | 4,4 | 98.5 % | 39.2 % | 0.0 % | 2.3 % | 0.0 % | 0.80/0.90 | 96.7 % | 17.3 % | - |  |
| 1671 | x-57_y-1 | south-strip | 1.179 | 0.84 | 4,4 | 100.0 % | 45.8 % | 0.0 % | 1.8 % | 0.0 % | 0.73/0.95 | 99.1 % | 3.0 % | - |  |
| 1672 | x-18_y-10 | outer | 1.176 | 0.71 | 4,4 | 99.3 % | 34.4 % | 0.0 % | 0.0 % | 0.0 % | - | 99.2 % | 0.4 % | - |  |
| 1673 | x-41_y-13 | outer | 1.176 | 0.64 | 12,4 | 99.7 % | 33.4 % | 0.0 % | 0.0 % | 0.0 % | - | 99.6 % | 0.0 % | - |  |
| 1674 | x16_y-17 | outer | 1.176 | 0.71 | 4,4 | 100.0 % | 42.8 % | 0.0 % | 8.8 % | 0.0 % | 0.50/0.78 | 100.0 % | 41.9 % | - |  |
| 1675 | x-51_y0 | south-strip | 1.176 | 0.75 | 4,4 | 98.3 % | 46.3 % | 0.0 % | 0.5 % | 0.0 % | 0.77/0.88 | 94.4 % | 3.4 % | - |  |
| 1676 | x15_y-7 | outer | 1.175 | 0.67 | 0,-4 | 98.1 % | 38.3 % | 0.0 % | 0.0 % | 0.0 % | - | 98.0 % | 0.0 % | - |  |
| 1677 | x-16_y-8 | inner-ring | 1.175 | 0.84 | 4,4 | 99.5 % | 38.0 % | 0.0 % | 1.0 % | 0.0 % | 0.80/0.86 | 98.0 % | 5.4 % | - |  |
| 1678 | x-53_y2 | south-strip | 1.175 | 0.75 | 4,4 | 98.0 % | 47.2 % | 0.0 % | 0.4 % | 0.0 % | 0.78/0.98 | 97.9 % | 4.7 % | - |  |
| 1679 | x-46_y-12 | outer | 1.174 | 0.70 | 0,-4 | 99.3 % | 34.7 % | 0.0 % | 0.0 % | 0.0 % | - | 99.3 % | 0.0 % | - |  |
| 1680 | x-11_y0 | inner-ring | 1.174 | 0.53 | 0,8 | 98.0 % | 48.1 % | 0.0 % | 2.4 % | 0.0 % | 0.72/0.88 | 97.4 % | 7.8 % | - |  |
| 1681 | x-52_y1 | south-strip | 1.174 | 0.74 | 4,4 | 99.9 % | 44.7 % | 0.0 % | 1.3 % | 0.0 % | 0.73/0.92 | 99.0 % | 2.0 % | - |  |
| 1682 | x-41_y0 | inner-ring | 1.172 | 0.72 | 4,4 | 99.3 % | 44.9 % | 0.0 % | 0.5 % | 0.0 % | 0.65/0.91 | 98.5 % | 9.4 % | - |  |
| 1683 | x-17_y-10 | outer | 1.172 | 0.77 | 4,4 | 96.6 % | 38.6 % | 0.0 % | 0.1 % | 0.0 % | - | 95.9 % | 10.7 % | - |  |
| 1684 | x-39_y-8 | outer | 1.171 | 0.81 | 4,4 | 99.6 % | 35.5 % | 0.0 % | 0.0 % | 0.0 % | 0.67/0.72 | 99.0 % | 3.7 % | - |  |
| 1685 | x-41_y-15 | outer | 1.171 | 0.75 | 0,-4 | 99.9 % | 33.2 % | 0.0 % | 0.0 % | 0.0 % | - | 99.9 % | 0.0 % | - |  |
| 1686 | x-18_y-15 | outer | 1.169 | 0.66 | 4,4 | 99.0 % | 36.0 % | 0.0 % | 1.1 % | 0.0 % | 0.54/0.51 | 99.1 % | 4.6 % | - |  |
| 1687 | x-24_y-11 | outer | 1.169 | 0.65 | 4,4 | 97.6 % | 40.1 % | 0.0 % | 0.0 % | 0.0 % | - | 97.8 % | 0.0 % | - |  |
| 1688 | x-22_y-5 | river-forest | 1.168 | 0.69 | 4,4 | 99.9 % | 33.5 % | 0.0 % | 0.0 % | 0.0 % | - | 99.9 % | 0.0 % | - |  |
| 1689 | x-27_y-6 | river-forest | 1.168 | 0.73 | 0,-4 | 98.1 % | 39.5 % | 0.0 % | 0.0 % | 0.0 % | - | 97.5 % | 0.0 % | - |  |
| 1690 | x-13_y-11 | outer | 1.168 | 0.65 | 4,4 | 100.0 % | 33.4 % | 0.0 % | 0.1 % | 0.0 % | 0.50/0.39 | 100.0 % | 0.2 % | - |  |
| 1691 | x-29_y-2 | inner-ring | 1.168 | 0.72 | 8,8 | 98.1 % | 44.8 % | 0.0 % | 1.5 % | 0.0 % | 0.82/0.95 | 96.2 % | 10.5 % | - |  |
| 1692 | x-25_y-3 | inner-ring | 1.167 | 0.68 | 4,4 | 99.2 % | 45.9 % | 0.0 % | 4.0 % | 0.0 % | 0.74/0.89 | 96.7 % | 15.4 % | - |  |
| 1693 | x23_y-4 | outer | 1.167 | 0.57 | 0,-4 | 98.9 % | 36.7 % | 0.1 % | 0.0 % | 0.0 % | - | 99.3 % | 0.0 % | - |  |
| 1694 | x-26_y-6 | river-forest | 1.167 | 0.71 | 4,4 | 98.8 % | 37.0 % | 0.0 % | 0.0 % | 0.0 % | - | 98.7 % | 0.0 % | - |  |
| 1695 | x-26_y1 | inner-ring | 1.166 | 0.78 | 0,0 | 94.5 % | 37.9 % | 0.0 % | 2.8 % | 0.0 % | 0.83/0.90 | 92.3 % | 45.9 % | - |  |
| 1696 | x-37_y-10 | outer | 1.165 | 0.65 | 4,0 | 99.7 % | 34.9 % | 0.0 % | 0.1 % | 0.0 % | - | 99.4 % | 0.2 % | - |  |
| 1697 | x-35_y-9 | outer | 1.163 | 0.48 | 8,4 | 99.9 % | 37.0 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | 0.1 % | - |  |
| 1698 | x-48_y-9 | outer | 1.163 | 0.58 | 0,-4 | 100.0 % | 34.1 % | 0.0 % | 0.3 % | 0.0 % | 0.65/0.51 | 99.9 % | 0.4 % | - |  |
| 1699 | x-38_y-12 | outer | 1.163 | 0.51 | 4,4 | 99.6 % | 35.5 % | 0.1 % | 0.1 % | 0.0 % | - | 99.8 % | 0.0 % | - |  |
| 1700 | x-38_y-3 | inner-ring | 1.162 | 0.74 | 4,4 | 98.6 % | 41.0 % | 0.0 % | 2.2 % | 0.0 % | 0.73/0.87 | 96.7 % | 20.0 % | - |  |
| 1701 | x-57_y0 | south-strip | 1.162 | 0.80 | 4,4 | 97.0 % | 45.3 % | 0.0 % | 1.3 % | 0.0 % | 0.72/0.94 | 95.2 % | 26.3 % | - |  |
| 1702 | x34_y-1 | inner-ring | 1.161 | 0.79 | 4,4 | 98.9 % | 47.8 % | 0.0 % | 1.9 % | 0.0 % | 0.77/0.91 | 97.6 % | 2.4 % | - |  |
| 1703 | x25_y-5 | outer | 1.161 | 0.67 | 8,4 | 99.2 % | 36.4 % | 0.0 % | 0.0 % | 0.0 % | - | 99.1 % | 0.0 % | - |  |
| 1704 | x-42_y-2 | inner-ring | 1.161 | 0.82 | 4,4 | 99.9 % | 40.1 % | 0.0 % | 1.0 % | 0.0 % | 0.51/0.73 | 99.6 % | 15.2 % | - |  |
| 1705 | x-40_y0 | inner-ring | 1.161 | 0.71 | 4,4 | 99.1 % | 42.0 % | 0.0 % | 1.3 % | 0.0 % | 0.83/0.94 | 94.0 % | 15.2 % | - |  |
| 1706 | x36_y1 | inner-ring | 1.161 | 0.38 | 4,8 | 38.6 % | 17.8 % | 0.0 % | 32.3 % | 0.0 % | 0.45/0.72 | 42.7 % | 9.9 % | - |  |
| 1707 | x-32_y-11 | outer | 1.158 | 0.47 | 8,4 | 99.9 % | 40.8 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | 0.0 % | - |  |
| 1708 | x-45_y-8 | outer | 1.157 | 0.62 | 4,4 | 99.9 % | 34.7 % | 0.0 % | 0.0 % | 0.0 % | 0.56/0.44 | 99.7 % | 0.1 % | - |  |
| 1709 | x38_y0 | inner-ring | 1.157 | 0.79 | 4,4 | 98.0 % | 49.2 % | 0.0 % | 0.6 % | 0.0 % | 0.62/0.78 | 92.1 % | 12.4 % | - |  |
| 1710 | x-17_y-12 | outer | 1.157 | 0.83 | 4,4 | 99.5 % | 40.0 % | 0.0 % | 1.9 % | 0.0 % | 0.62/0.75 | 99.1 % | 13.3 % | - |  |
| 1711 | x-37_y-4 | inner-ring | 1.157 | 0.83 | 4,4 | 99.0 % | 37.2 % | 0.0 % | 0.1 % | 0.0 % | 0.69/0.78 | 98.0 % | 12.0 % | - |  |
| 1712 | x-42_y-13 | outer | 1.157 | 0.67 | 4,4 | 98.7 % | 36.1 % | 0.0 % | 0.0 % | 0.0 % | - | 98.1 % | 5.4 % | - |  |
| 1713 | x-24_y-10 | outer | 1.157 | 0.62 | 8,4 | 98.3 % | 39.9 % | 0.0 % | 0.1 % | 0.0 % | - | 98.1 % | 0.0 % | - |  |
| 1714 | x-18_y-16 | outer | 1.156 | 0.65 | 4,4 | 99.7 % | 35.6 % | 0.0 % | 0.3 % | 0.0 % | 0.49/0.54 | 99.2 % | 5.8 % | - |  |
| 1715 | x-43_y-8 | outer | 1.155 | 0.50 | 4,4 | 100.0 % | 35.5 % | 0.1 % | 0.3 % | 0.0 % | 0.77/0.46 | 100.0 % | 0.0 % | - |  |
| 1716 | x10_y-8 | outer | 1.155 | 0.79 | 4,4 | 98.9 % | 40.5 % | 0.0 % | 1.0 % | 0.0 % | 0.75/0.86 | 98.4 % | 10.1 % | - |  |
| 1717 | x8_y-6 | outer | 1.155 | 0.84 | 4,4 | 100.0 % | 38.3 % | 0.0 % | 0.5 % | 0.0 % | 0.86/0.93 | 100.0 % | 1.9 % | - |  |
| 1718 | x-33_y1 | inner-ring | 1.154 | 0.75 | 4,4 | 96.8 % | 40.7 % | 0.0 % | 2.0 % | 0.0 % | 0.64/0.80 | 93.6 % | 36.9 % | - |  |
| 1719 | x-38_y-17 | outer | 1.154 | 0.54 | 8,-4 | 99.6 % | 36.6 % | 0.0 % | 0.4 % | 0.0 % | 0.00/0.55 | 99.6 % | 0.0 % | - |  |
| 1720 | x-24_y-5 | river-forest | 1.153 | 0.73 | 0,-4 | 97.8 % | 41.4 % | 0.0 % | 0.0 % | 0.0 % | - | 97.7 % | 0.1 % | - |  |
| 1721 | x-47_y-11 | outer | 1.152 | 0.73 | 4,0 | 100.0 % | 34.8 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | 0.0 % | - |  |
| 1722 | x-13_y-7 | inner-ring | 1.151 | 0.71 | 4,4 | 97.6 % | 46.7 % | 0.0 % | 2.5 % | 0.0 % | 0.91/0.93 | 94.0 % | 11.0 % | - |  |
| 1723 | x-38_y-10 | outer | 1.151 | 0.64 | 4,0 | 99.6 % | 36.4 % | 0.0 % | 0.0 % | 0.0 % | - | 99.3 % | 0.0 % | - |  |
| 1724 | x-20_y-6 | river-forest | 1.150 | 0.72 | 4,4 | 99.6 % | 39.4 % | 0.0 % | 0.3 % | 0.0 % | 0.65/0.76 | 99.6 % | 5.6 % | - |  |
| 1725 | x8_y-7 | outer | 1.150 | 0.88 | 4,4 | 99.7 % | 39.7 % | 0.0 % | 0.5 % | 0.0 % | 0.78/0.87 | 99.6 % | 3.0 % | - |  |
| 1726 | x-52_y0 | south-strip | 1.150 | 0.76 | 4,4 | 99.6 % | 41.3 % | 0.0 % | 0.4 % | 0.0 % | 0.84/0.95 | 99.4 % | 3.1 % | - |  |
| 1727 | x0_y-8 | river-forest | 1.149 | 0.64 | 4,4 | 99.6 % | 36.3 % | 0.3 % | 1.0 % | 0.0 % | - | 99.2 % | 6.9 % | - |  |
| 1728 | x25_y2 | inner-ring | 1.149 | 0.03 | 0,-4 | 16.4 % | 22.2 % | 0.0 % | 31.4 % | 0.0 % | - | 35.1 % | 0.0 % | - |  |
| 1729 | x-39_y-7 | outer | 1.149 | 0.71 | 0,-4 | 99.7 % | 35.4 % | 0.0 % | 0.0 % | 0.0 % | 0.32/0.55 | 99.7 % | 1.3 % | - |  |
| 1730 | x-25_y-7 | outer | 1.147 | 0.55 | 8,-8 | 99.6 % | 37.3 % | 0.0 % | 0.3 % | 0.0 % | - | 99.3 % | 0.0 % | - |  |
| 1731 | x-21_y-4 | inner-ring | 1.147 | 0.72 | 4,4 | 98.7 % | 41.4 % | 0.0 % | 0.5 % | 0.0 % | 0.74/0.88 | 96.8 % | 15.5 % | - |  |
| 1732 | x-37_y-8 | outer | 1.146 | 0.75 | 4,4 | 99.9 % | 35.6 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | 0.0 % | - |  |
| 1733 | x-26_y-11 | outer | 1.145 | 0.67 | 0,-4 | 99.9 % | 35.8 % | 0.0 % | 0.0 % | 0.0 % | - | 99.9 % | 0.0 % | - |  |
| 1734 | x-29_y-5 | river-forest | 1.144 | 0.56 | 4,0 | 99.7 % | 37.7 % | 0.1 % | 0.0 % | 0.0 % | - | 99.0 % | 0.0 % | - |  |
| 1735 | x-32_y-7 | outer | 1.144 | 0.67 | 4,4 | 99.2 % | 37.5 % | 0.0 % | 0.1 % | 0.0 % | 0.54/0.55 | 99.7 % | 1.9 % | - |  |
| 1736 | x-38_y-8 | outer | 1.143 | 0.74 | 4,4 | 99.4 % | 40.8 % | 0.0 % | 0.0 % | 0.0 % | 0.52/0.60 | 99.3 % | 2.4 % | - |  |
| 1737 | x37_y-3 | river-forest | 1.143 | 0.77 | 4,4 | 99.7 % | 45.2 % | 0.0 % | 1.4 % | 0.0 % | 0.81/0.91 | 98.4 % | 1.5 % | - |  |
| 1738 | x-36_y-3 | inner-ring | 1.142 | 0.84 | 4,4 | 99.5 % | 43.0 % | 0.0 % | 1.3 % | 0.0 % | 0.73/0.89 | 99.1 % | 10.7 % | - |  |
| 1739 | x-25_y-15 | outer | 1.142 | 0.67 | 0,-4 | 99.9 % | 36.2 % | 0.0 % | 0.0 % | 0.0 % | - | 99.8 % | 0.0 % | - |  |
| 1740 | x17_y0 | inner-ring | 1.141 | 0.81 | 4,4 | 97.2 % | 54.7 % | 0.0 % | 0.0 % | 0.0 % | 0.71/0.83 | 91.4 % | 2.8 % | - |  |
| 1741 | x-31_y-9 | outer | 1.140 | 0.64 | 0,-4 | 99.7 % | 36.9 % | 0.0 % | 0.0 % | 0.0 % | - | 99.7 % | 0.0 % | - |  |
| 1742 | x-36_y1 | inner-ring | 1.140 | 0.74 | 4,4 | 99.0 % | 47.0 % | 0.0 % | 2.2 % | 0.0 % | 0.57/0.80 | 97.1 % | 19.9 % | - |  |
| 1743 | x4_y-5 | inner-ring | 1.140 | 0.78 | 4,4 | 100.0 % | 40.8 % | 0.0 % | 1.3 % | 0.0 % | 0.75/0.88 | 99.8 % | 8.8 % | - |  |
| 1744 | x-42_y-7 | outer | 1.139 | 0.71 | 4,4 | 99.3 % | 39.3 % | 0.1 % | 0.6 % | 0.0 % | 0.57/0.49 | 98.7 % | 2.7 % | - |  |
| 1745 | x3_y-9 | river-forest | 1.137 | 0.81 | 4,4 | 99.4 % | 39.2 % | 0.0 % | 0.3 % | 0.0 % | 0.73/0.85 | 99.4 % | 11.1 % | - |  |
| 1746 | x-26_y-10 | outer | 1.137 | 0.69 | 0,-4 | 99.6 % | 37.5 % | 0.0 % | 0.0 % | 0.0 % | - | 99.6 % | 0.0 % | - |  |
| 1747 | x-34_y-5 | river-forest | 1.137 | 0.59 | 8,8 | 98.8 % | 40.5 % | 0.0 % | 0.4 % | 0.0 % | 0.63/0.75 | 98.3 % | 13.1 % | - |  |
| 1748 | x-31_y-6 | river-forest | 1.136 | 0.65 | -4,-4 | 98.2 % | 42.2 % | 0.0 % | 0.1 % | 0.0 % | - | 97.9 % | 0.3 % | - |  |
| 1749 | x-43_y-9 | outer | 1.135 | 0.64 | 4,4 | 100.0 % | 36.1 % | 0.0 % | 0.0 % | 0.0 % | 0.56/0.48 | 100.0 % | 0.7 % | - |  |
| 1750 | x-13_y0 | inner-ring | 1.134 | 0.80 | 4,4 | 97.9 % | 48.5 % | 0.0 % | 0.9 % | 0.0 % | 0.64/0.79 | 95.1 % | 13.4 % | - |  |
| 1751 | x33_y-3 | river-forest | 1.134 | 0.82 | 4,4 | 99.0 % | 47.6 % | 0.0 % | 0.1 % | 0.0 % | 0.76/0.86 | 96.5 % | 0.4 % | - |  |
| 1752 | x41_y-2 | outer | 1.134 | 0.82 | 4,4 | 100.0 % | 44.2 % | 0.0 % | 0.1 % | 0.0 % | 0.79/0.97 | 100.0 % | 3.5 % | - |  |
| 1753 | x-42_y-3 | inner-ring | 1.133 | 0.74 | 4,4 | 99.9 % | 44.9 % | 0.0 % | 2.0 % | 0.0 % | 0.72/0.89 | 99.9 % | 8.5 % | - |  |
| 1754 | x-54_y0 | south-strip | 1.133 | 0.72 | 4,4 | 99.4 % | 49.8 % | 0.0 % | 0.1 % | 0.0 % | 0.72/0.97 | 98.6 % | 4.1 % | - |  |
| 1755 | x-32_y-6 | outer | 1.131 | 0.68 | 4,4 | 97.7 % | 42.8 % | 0.0 % | 0.4 % | 0.0 % | 0.81/0.75 | 97.9 % | 3.1 % | - |  |
| 1756 | x27_y-2 | river-forest | 1.131 | 0.86 | 4,4 | 99.2 % | 45.6 % | 0.0 % | 0.4 % | 0.0 % | 0.73/0.81 | 97.5 % | 0.8 % | - |  |
| 1757 | x-25_y-6 | river-forest | 1.131 | 0.80 | 0,-4 | 100.0 % | 36.9 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | 0.0 % | - |  |
| 1758 | x-33_y-10 | outer | 1.131 | 0.59 | 4,4 | 98.6 % | 41.7 % | 0.0 % | 0.0 % | 0.0 % | - | 98.0 % | 0.1 % | - |  |
| 1759 | x-19_y-3 | inner-ring | 1.128 | 0.64 | 8,4 | 99.0 % | 43.2 % | 0.0 % | 2.4 % | 0.0 % | 0.73/0.89 | 95.9 % | 25.8 % | - |  |
| 1760 | x-28_y-9 | outer | 1.128 | 0.57 | 0,0 | 100.0 % | 37.2 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | 0.0 % | - |  |
| 1761 | x-30_y-7 | outer | 1.128 | 0.77 | 4,4 | 100.0 % | 37.2 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | 0.0 % | - |  |
| 1762 | x-51_y2 | south-strip | 1.127 | 0.71 | 4,4 | 100.0 % | 43.3 % | 0.0 % | 2.4 % | 0.0 % | 0.85/0.95 | 99.5 % | 8.8 % | - |  |
| 1763 | x-39_y-2 | inner-ring | 1.127 | 0.77 | 4,4 | 99.0 % | 40.2 % | 0.0 % | 1.8 % | 0.0 % | 0.72/0.80 | 97.1 % | 18.8 % | - |  |
| 1764 | x-37_y-7 | outer | 1.127 | 0.73 | 0,-4 | 98.8 % | 40.5 % | 0.0 % | 0.0 % | 0.0 % | 0.00/0.39 | 99.2 % | 0.0 % | - |  |
| 1765 | x-18_y-8 | outer | 1.125 | 0.77 | 4,4 | 99.3 % | 40.3 % | 0.0 % | 2.4 % | 0.0 % | 0.62/0.82 | 98.1 % | 30.2 % | - |  |
| 1766 | x32_y-2 | river-forest | 1.125 | 0.67 | 4,4 | 99.1 % | 51.6 % | 0.0 % | 0.3 % | 0.0 % | 0.66/0.83 | 96.3 % | 0.8 % | - |  |
| 1767 | x-52_y2 | south-strip | 1.123 | 0.65 | 4,4 | 99.7 % | 43.0 % | 0.0 % | 0.6 % | 0.0 % | 0.82/0.95 | 99.9 % | 5.9 % | - |  |
| 1768 | x30_y-2 | river-forest | 1.121 | 0.73 | 4,4 | 98.9 % | 53.4 % | 0.0 % | 0.0 % | 0.0 % | 0.66/0.88 | 96.0 % | 3.7 % | - |  |
| 1769 | x-14_y-6 | inner-ring | 1.121 | 0.67 | 4,4 | 99.3 % | 45.8 % | 0.1 % | 4.2 % | 0.0 % | 0.79/0.91 | 98.1 % | 20.9 % | - |  |
| 1770 | x-35_y-6 | outer | 1.121 | 0.68 | 0,0 | 97.4 % | 43.6 % | 0.1 % | 0.0 % | 0.0 % | 0.85/0.63 | 95.4 % | 9.3 % | - |  |
| 1771 | x-17_y-7 | river-forest | 1.120 | 0.72 | 4,4 | 99.2 % | 41.6 % | 0.0 % | 1.0 % | 0.0 % | 0.80/0.87 | 96.5 % | 14.3 % | - |  |
| 1772 | x-18_y-17 | outer | 1.120 | 0.69 | 8,4 | 99.0 % | 41.4 % | 0.1 % | 0.4 % | 0.0 % | 0.35/0.41 | 98.0 % | 9.4 % | - |  |
| 1773 | x7_y-2 | inner-ring | 1.120 | 0.80 | 4,4 | 99.2 % | 43.6 % | 0.0 % | 0.9 % | 0.0 % | 0.71/0.82 | 97.6 % | 11.3 % | - |  |
| 1774 | x-29_y1 | inner-ring | 1.119 | 0.68 | 4,8 | 98.6 % | 42.3 % | 0.0 % | 1.5 % | 0.0 % | 0.74/0.95 | 97.2 % | 29.6 % | - |  |
| 1775 | x-20_y-4 | inner-ring | 1.119 | 0.75 | 4,4 | 98.9 % | 43.5 % | 0.0 % | 1.4 % | 0.0 % | 0.77/0.84 | 97.2 % | 12.0 % | - |  |
| 1776 | x21_y2 | inner-ring | 1.118 | 0.02 | 0,-28 | 15.2 % | 19.8 % | 0.0 % | 40.7 % | 0.0 % | - | 38.2 % | 0.0 % | - |  |
| 1777 | x-15_y-4 | inner-ring | 1.116 | 0.84 | 4,4 | 96.2 % | 42.0 % | 0.0 % | 0.8 % | 0.0 % | 0.78/0.89 | 96.1 % | 29.6 % | - |  |
| 1778 | x-45_y0 | south-strip | 1.116 | 0.70 | 4,4 | 99.6 % | 41.2 % | 0.0 % | 1.8 % | 0.0 % | 0.84/0.94 | 99.4 % | 14.3 % | - |  |
| 1779 | x-62_y4 | south-strip | 1.114 | -0.04 | 0,-32 | 13.5 % | 16.6 % | 0.0 % | 49.0 % | 0.0 % | - | 38.6 % | 0.0 % | - |  |
| 1780 | x28_y0 | inner-ring | 1.113 | 0.73 | 4,4 | 99.2 % | 48.9 % | 0.0 % | 1.3 % | 0.0 % | 0.61/0.75 | 96.7 % | 8.4 % | - |  |
| 1781 | x-31_y-11 | outer | 1.113 | 0.61 | 8,-4 | 99.7 % | 39.4 % | 0.0 % | 0.0 % | 0.0 % | - | 99.9 % | 0.0 % | - |  |
| 1782 | x-31_y-7 | outer | 1.113 | 0.74 | 4,4 | 99.4 % | 40.5 % | 0.0 % | 0.0 % | 0.0 % | - | 99.4 % | 0.0 % | - |  |
| 1783 | x-17_y-13 | outer | 1.112 | 0.85 | 4,4 | 98.6 % | 41.2 % | 0.0 % | 0.9 % | 0.0 % | 0.80/0.86 | 97.4 % | 16.2 % | - |  |
| 1784 | x-9_y0 | sonhos-boca | 1.112 | 0.82 | 4,4 | 97.0 % | 50.9 % | 0.0 % | 0.5 % | 0.0 % | 0.83/0.90 | 92.0 % | 12.0 % | - |  |
| 1785 | x-22_y-2 | inner-ring | 1.111 | 0.69 | 4,4 | 99.0 % | 42.2 % | 0.0 % | 1.5 % | 0.0 % | 0.86/0.94 | 97.6 % | 16.0 % | - |  |
| 1786 | x7_y-10 | outer | 1.111 | 0.80 | 0,0 | 90.1 % | 53.1 % | 0.0 % | 1.8 % | 0.0 % | 0.58/0.82 | 89.5 % | 63.1 % | - |  |
| 1787 | x-33_y-8 | outer | 1.110 | 0.56 | 4,4 | 97.8 % | 43.3 % | 0.0 % | 0.0 % | 0.0 % | 0.77/0.67 | 98.3 % | 3.6 % | - |  |
| 1788 | x-29_y-7 | outer | 1.109 | 0.59 | 4,4 | 99.5 % | 40.4 % | 0.0 % | 0.0 % | 0.0 % | - | 99.7 % | 0.0 % | - |  |
| 1789 | x-23_y-17 | outer | 1.108 | 0.56 | 4,4 | 99.3 % | 40.2 % | 0.1 % | 0.1 % | 0.0 % | 0.34/0.18 | 99.2 % | 3.9 % | - |  |
| 1790 | x-16_y-17 | outer | 1.108 | 0.69 | 4,4 | 99.7 % | 37.4 % | 0.0 % | 0.5 % | 0.0 % | 0.49/0.49 | 99.6 % | 7.9 % | - |  |
| 1791 | x-23_y-11 | outer | 1.107 | 0.62 | 0,-4 | 99.7 % | 40.4 % | 0.0 % | 0.0 % | 0.0 % | - | 99.5 % | 0.1 % | - |  |
| 1792 | x-10_y-3 | sonhos-boca | 1.106 | 0.67 | 4,4 | 99.7 % | 43.1 % | 0.0 % | 1.3 % | 0.0 % | 0.94/0.98 | 100.0 % | 3.2 % | - |  |
| 1793 | x-17_y-5 | inner-ring | 1.105 | 0.73 | 4,4 | 99.0 % | 36.7 % | 0.0 % | 2.3 % | 0.0 % | 0.88/0.93 | 98.2 % | 28.0 % | - |  |
| 1794 | x-12_y0 | inner-ring | 1.104 | 0.81 | 4,4 | 98.9 % | 49.1 % | 0.0 % | 1.9 % | 0.0 % | 0.74/0.83 | 98.5 % | 4.7 % | - |  |
| 1795 | x38_y-1 | inner-ring | 1.103 | 0.77 | 4,4 | 99.4 % | 46.6 % | 0.0 % | 1.0 % | 0.0 % | 0.83/0.91 | 98.7 % | 2.9 % | - |  |
| 1796 | x-19_y-14 | outer | 1.103 | 0.87 | 4,4 | 99.5 % | 43.9 % | 0.0 % | 0.9 % | 0.0 % | 0.75/0.77 | 95.3 % | 8.6 % | - |  |
| 1797 | x-35_y0 | inner-ring | 1.103 | 0.67 | 4,4 | 99.4 % | 46.9 % | 0.0 % | 2.5 % | 0.0 % | 0.81/0.93 | 98.9 % | 12.2 % | - |  |
| 1798 | x-42_y0 | inner-ring | 1.102 | 0.80 | 4,4 | 99.6 % | 44.7 % | 0.0 % | 0.6 % | 0.0 % | 0.67/0.90 | 99.4 % | 18.8 % | - |  |
| 1799 | x-29_y-10 | outer | 1.101 | 0.69 | 0,-4 | 99.9 % | 40.1 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | 0.1 % | - |  |
| 1800 | x-11_y-4 | inner-ring | 1.100 | 0.68 | 4,8 | 99.3 % | 51.1 % | 0.0 % | 2.8 % | 0.0 % | 0.82/0.94 | 96.8 % | 10.2 % | - |  |
| 1801 | x1_y-8 | river-forest | 1.098 | 0.75 | 8,4 | 99.4 % | 37.6 % | 0.0 % | 0.9 % | 0.0 % | 0.62/0.72 | 99.2 % | 22.2 % | - |  |
| 1802 | x29_y2 | inner-ring | 1.097 | 0.06 | 8,32 | 18.7 % | 24.9 % | 0.0 % | 28.4 % | 0.0 % | - | 40.3 % | 0.0 % | - |  |
| 1803 | x-21_y-6 | river-forest | 1.097 | 0.61 | 4,4 | 99.3 % | 43.2 % | 0.1 % | 0.0 % | 0.0 % | - | 99.0 % | 0.1 % | - |  |
| 1804 | x7_y-4 | inner-ring | 1.097 | 0.81 | 4,4 | 99.6 % | 40.3 % | 0.0 % | 2.9 % | 0.0 % | 0.73/0.85 | 98.9 % | 27.6 % | - |  |
| 1805 | x-22_y-6 | river-forest | 1.096 | 0.76 | 0,0 | 99.3 % | 42.5 % | 0.0 % | 0.0 % | 0.0 % | - | 99.2 % | 0.2 % | - |  |
| 1806 | x-29_y-11 | outer | 1.096 | 0.70 | 0,0 | 100.0 % | 40.4 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | 0.0 % | - |  |
| 1807 | x0_y-10 | river-forest | 1.096 | 0.70 | 0,0 | 56.1 % | 40.9 % | 0.0 % | 0.5 % | 0.0 % | - | 40.4 % | 0.0 % | - |  |
| 1808 | x-15_y-6 | inner-ring | 1.094 | 0.76 | 8,8 | 97.8 % | 40.6 % | 0.0 % | 1.5 % | 0.0 % | 0.84/0.86 | 95.4 % | 25.9 % | - |  |
| 1809 | x-25_y-16 | outer | 1.094 | 0.63 | 0,-4 | 98.0 % | 41.2 % | 0.0 % | 0.1 % | 0.0 % | - | 97.6 % | 12.1 % | - |  |
| 1810 | x-55_y0 | south-strip | 1.094 | 0.77 | 4,4 | 99.9 % | 45.8 % | 0.0 % | 0.1 % | 0.0 % | 0.81/0.96 | 99.9 % | 6.3 % | - |  |
| 1811 | x-53_y0 | south-strip | 1.093 | 0.78 | 0,4 | 99.7 % | 47.6 % | 0.0 % | 0.1 % | 0.0 % | 0.84/0.97 | 98.9 % | 3.3 % | - |  |
| 1812 | x-23_y-12 | outer | 1.093 | 0.59 | 0,-4 | 99.9 % | 41.0 % | 0.0 % | 0.0 % | 0.0 % | 0.01/0.44 | 99.8 % | 0.2 % | - |  |
| 1813 | x-29_y-9 | outer | 1.093 | 0.51 | 8,0 | 100.0 % | 40.7 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | 0.0 % | - |  |
| 1814 | x-30_y-8 | outer | 1.092 | 0.54 | -4,-8 | 99.7 % | 41.9 % | 0.0 % | 0.0 % | 0.0 % | - | 99.5 % | 0.0 % | - |  |
| 1815 | x-25_y-4 | inner-ring | 1.092 | 0.76 | 4,4 | 99.0 % | 43.5 % | 0.0 % | 0.6 % | 0.0 % | 0.80/0.84 | 98.8 % | 7.2 % | - |  |
| 1816 | x39_y-3 | river-forest | 1.090 | 0.71 | 4,4 | 99.7 % | 45.5 % | 0.0 % | 0.3 % | 0.0 % | 0.80/0.88 | 99.1 % | 3.1 % | - |  |
| 1817 | x-16_y-10 | river-forest | 1.089 | 0.80 | 4,4 | 99.4 % | 42.1 % | 0.0 % | 0.3 % | 0.0 % | 0.73/0.75 | 98.4 % | 6.7 % | - |  |
| 1818 | x9_y-5 | river-forest | 1.089 | 0.86 | 4,4 | 99.0 % | 41.3 % | 0.0 % | 0.5 % | 0.0 % | 0.62/0.90 | 98.8 % | 36.1 % | - |  |
| 1819 | x40_y-2 | river-forest | 1.089 | 0.79 | 4,4 | 99.6 % | 49.5 % | 0.0 % | 1.3 % | 0.0 % | 0.84/0.95 | 98.7 % | 3.7 % | - |  |
| 1820 | x-18_y-5 | inner-ring | 1.089 | 0.76 | 4,8 | 99.4 % | 36.0 % | 0.0 % | 2.4 % | 0.0 % | 0.96/0.94 | 97.5 % | 27.3 % | - |  |
| 1821 | x-1_y0 | centro | 1.088 | 0.69 | 4,4 | 98.4 % | 52.1 % | 0.3 % | 1.8 % | 0.0 % | 0.88/0.76 | 93.3 % | 7.3 % | - |  |
| 1822 | x35_y-1 | inner-ring | 1.087 | 0.83 | 4,4 | 99.2 % | 50.1 % | 0.0 % | 0.8 % | 0.0 % | 0.81/0.89 | 97.2 % | 2.4 % | - |  |
| 1823 | x-39_y0 | inner-ring | 1.085 | 0.71 | 4,4 | 99.0 % | 42.6 % | 0.1 % | 1.7 % | 0.0 % | 0.82/0.93 | 98.1 % | 24.7 % | - |  |
| 1824 | x14_y-6 | river-forest | 1.085 | 0.77 | 4,4 | 98.0 % | 51.4 % | 0.0 % | 0.0 % | 0.0 % | 0.66/0.66 | 94.2 % | 0.1 % | - |  |
| 1825 | x7_y-8 | outer | 1.084 | 0.70 | 0,4 | 99.6 % | 39.9 % | 0.0 % | 1.0 % | 0.0 % | 0.86/0.85 | 98.6 % | 11.9 % | - |  |
| 1826 | x32_y-1 | inner-ring | 1.083 | 0.77 | 4,4 | 99.4 % | 51.7 % | 0.0 % | 0.1 % | 0.0 % | 0.72/0.89 | 98.0 % | 4.2 % | - |  |
| 1827 | x19_y0 | inner-ring | 1.082 | 0.85 | 4,4 | 97.4 % | 57.5 % | 0.0 % | 2.2 % | 0.0 % | 0.78/0.82 | 93.7 % | 4.3 % | - |  |
| 1828 | x-13_y-6 | inner-ring | 1.082 | 0.81 | 4,4 | 99.6 % | 41.0 % | 0.0 % | 2.0 % | 0.0 % | 0.85/0.90 | 99.8 % | 16.9 % | - |  |
| 1829 | x-23_y-6 | river-forest | 1.082 | 0.70 | 4,4 | 99.6 % | 42.9 % | 0.0 % | 0.0 % | 0.0 % | - | 99.7 % | 0.0 % | - |  |
| 1830 | x-25_y-9 | outer | 1.082 | 0.55 | 0,-4 | 99.7 % | 42.6 % | 0.0 % | 0.0 % | 0.0 % | - | 99.8 % | 0.0 % | - |  |
| 1831 | x12_y-6 | outer | 1.082 | 0.79 | 4,4 | 99.0 % | 49.6 % | 0.0 % | 0.9 % | 0.0 % | 0.74/0.94 | 97.9 % | 16.2 % | - |  |
| 1832 | x-54_y2 | south-strip | 1.081 | 0.79 | 4,4 | 99.7 % | 49.0 % | 0.0 % | 1.3 % | 0.0 % | 0.85/0.98 | 99.7 % | 5.4 % | - |  |
| 1833 | x-15_y-7 | inner-ring | 1.080 | 0.78 | 4,4 | 99.7 % | 42.5 % | 0.0 % | 1.5 % | 0.0 % | 0.86/0.93 | 100.0 % | 13.3 % | - |  |
| 1834 | x14_y-1 | inner-ring | 1.080 | 0.69 | 4,4 | 99.2 % | 50.3 % | 0.0 % | 1.5 % | 0.0 % | 0.84/0.92 | 97.4 % | 6.0 % | - |  |
| 1835 | x2_y-7 | inner-ring | 1.079 | 0.85 | 4,4 | 100.0 % | 42.0 % | 0.0 % | 0.4 % | 0.0 % | 0.72/0.82 | 100.0 % | 11.7 % | - |  |
| 1836 | x23_y0 | inner-ring | 1.079 | 0.66 | 4,8 | 99.6 % | 55.1 % | 0.0 % | 0.4 % | 0.0 % | 0.65/0.88 | 98.0 % | 4.3 % | - |  |
| 1837 | x11_y-7 | outer | 1.077 | 0.83 | 4,4 | 99.9 % | 41.7 % | 0.0 % | 0.5 % | 0.0 % | 0.78/0.90 | 99.7 % | 16.5 % | - |  |
| 1838 | x18_y0 | inner-ring | 1.077 | 0.71 | 4,4 | 97.3 % | 55.8 % | 0.0 % | 0.5 % | 0.0 % | 0.77/0.81 | 92.7 % | 4.7 % | - |  |
| 1839 | x-26_y-8 | outer | 1.077 | 0.68 | 0,-4 | 99.6 % | 43.5 % | 0.0 % | 0.0 % | 0.0 % | - | 99.6 % | 0.0 % | - |  |
| 1840 | x-15_y-8 | inner-ring | 1.076 | 0.78 | 4,4 | 100.0 % | 45.4 % | 0.0 % | 0.6 % | 0.0 % | 0.71/0.84 | 100.0 % | 10.2 % | - |  |
| 1841 | x30_y0 | inner-ring | 1.076 | 0.72 | 4,4 | 99.0 % | 49.6 % | 0.0 % | 0.6 % | 0.0 % | 0.73/0.87 | 98.2 % | 9.8 % | - |  |
| 1842 | x-27_y-8 | outer | 1.075 | 0.52 | 4,0 | 100.0 % | 42.7 % | 0.0 % | 0.0 % | 0.0 % | - | 99.8 % | 0.0 % | - |  |
| 1843 | x3_y-7 | inner-ring | 1.075 | 0.75 | 4,4 | 99.3 % | 41.5 % | 0.0 % | 0.3 % | 0.0 % | 0.80/0.87 | 99.0 % | 15.1 % | - |  |
| 1844 | x-15_y0 | inner-ring | 1.074 | 0.70 | 4,4 | 99.9 % | 51.1 % | 0.0 % | 1.8 % | 0.0 % | 0.72/0.85 | 99.8 % | 3.9 % | - |  |
| 1845 | x-30_y-2 | inner-ring | 1.074 | 0.80 | 4,4 | 99.0 % | 49.5 % | 0.0 % | 0.4 % | 0.0 % | 0.69/0.92 | 99.0 % | 16.7 % | - |  |
| 1846 | x-29_y-6 | river-forest | 1.073 | 0.67 | 4,4 | 100.0 % | 42.7 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | 0.0 % | - |  |
| 1847 | x-35_y-1 | inner-ring | 1.073 | 0.76 | 4,4 | 99.7 % | 43.6 % | 0.0 % | 0.6 % | 0.0 % | 0.80/0.94 | 98.1 % | 20.2 % | - |  |
| 1848 | x-30_y-6 | river-forest | 1.072 | 0.55 | 4,0 | 99.6 % | 44.0 % | 0.0 % | 0.0 % | 0.0 % | - | 99.6 % | 0.0 % | - |  |
| 1849 | x-3_y2 | sonhos-boca | 1.071 | 0.16 | 0,0 | 30.9 % | 23.9 % | 0.0 % | 38.3 % | 0.0 % | - | 42.6 % | 0.6 % | - |  |
| 1850 | x-24_y-4 | inner-ring | 1.070 | 0.81 | 4,4 | 99.6 % | 46.2 % | 0.0 % | 1.8 % | 0.0 % | 0.82/0.88 | 98.8 % | 10.6 % | - |  |
| 1851 | x-37_y1 | inner-ring | 1.069 | 0.79 | 4,4 | 98.6 % | 49.6 % | 0.0 % | 1.1 % | 0.0 % | 0.63/0.85 | 94.6 % | 29.5 % | - |  |
| 1852 | x-31_y0 | inner-ring | 1.067 | 0.74 | 4,4 | 99.9 % | 50.4 % | 0.0 % | 3.2 % | 0.0 % | 0.85/0.96 | 100.0 % | 9.6 % | - |  |
| 1853 | x8_y-1 | inner-ring | 1.067 | 0.81 | 0,4 | 99.6 % | 47.7 % | 0.0 % | 1.7 % | 0.0 % | 0.86/0.92 | 99.0 % | 7.3 % | - |  |
| 1854 | x28_y-1 | inner-ring | 1.065 | 0.81 | 4,4 | 99.3 % | 51.8 % | 0.0 % | 0.5 % | 0.0 % | 0.77/0.87 | 97.7 % | 3.0 % | - |  |
| 1855 | x9_y0 | inner-ring | 1.065 | 0.68 | 4,4 | 97.4 % | 43.1 % | 0.0 % | 2.8 % | 0.0 % | 0.61/0.72 | 95.8 % | 42.0 % | - |  |
| 1856 | x-22_y-4 | inner-ring | 1.063 | 0.71 | 4,4 | 98.9 % | 43.0 % | 0.0 % | 0.9 % | 0.0 % | 0.81/0.86 | 99.1 % | 16.6 % | - |  |
| 1857 | x10_y0 | inner-ring | 1.063 | 0.79 | 4,4 | 99.1 % | 46.4 % | 0.0 % | 1.4 % | 0.0 % | 0.69/0.83 | 97.6 % | 23.4 % | - |  |
| 1858 | x0_y0 | centro | 1.061 | 0.73 | 4,4 | 97.1 % | 51.5 % | 0.0 % | 1.8 % | 0.0 % | 0.80/0.80 | 93.5 % | 16.5 % | - |  |
| 1859 | x-2_y0 | centro | 1.060 | 0.75 | 0,4 | 97.5 % | 47.9 % | 0.0 % | 1.8 % | 0.0 % | 0.81/0.87 | 97.0 % | 21.5 % | - |  |
| 1860 | x-27_y-1 | inner-ring | 1.060 | 0.73 | 0,4 | 99.7 % | 49.7 % | 0.0 % | 1.5 % | 0.0 % | 0.67/0.87 | 99.5 % | 17.1 % | - |  |
| 1861 | x-25_y-8 | outer | 1.060 | 0.65 | 4,0 | 100.0 % | 44.0 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | 0.0 % | - |  |
| 1862 | x3_y-6 | inner-ring | 1.060 | 0.75 | 4,4 | 100.0 % | 45.0 % | 0.0 % | 0.4 % | 0.0 % | 0.83/0.89 | 100.0 % | 5.4 % | - |  |
| 1863 | x-21_y-3 | inner-ring | 1.059 | 0.80 | 4,4 | 99.6 % | 43.6 % | 0.0 % | 0.5 % | 0.0 % | 0.65/0.79 | 98.5 % | 22.1 % | - |  |
| 1864 | x9_y-1 | inner-ring | 1.058 | 0.87 | 4,4 | 99.7 % | 48.9 % | 0.0 % | 1.8 % | 0.0 % | 0.84/0.90 | 99.6 % | 4.9 % | - |  |
| 1865 | x-56_y2 | south-strip | 1.058 | 0.79 | 4,4 | 99.6 % | 52.1 % | 0.0 % | 1.0 % | 0.0 % | 0.85/0.97 | 97.7 % | 6.7 % | - |  |
| 1866 | x29_y-2 | river-forest | 1.058 | 0.79 | 4,4 | 98.9 % | 53.2 % | 0.0 % | 0.0 % | 0.0 % | 0.79/0.88 | 95.4 % | 4.4 % | - |  |
| 1867 | x-16_y-9 | river-forest | 1.057 | 0.78 | 4,4 | 99.3 % | 39.6 % | 0.0 % | 0.5 % | 0.0 % | 0.79/0.86 | 99.2 % | 23.4 % | - |  |
| 1868 | x-23_y0 | inner-ring | 1.056 | 0.68 | 4,4 | 98.6 % | 51.7 % | 0.0 % | 2.2 % | 0.0 % | 0.89/0.90 | 95.0 % | 10.9 % | - |  |
| 1869 | x13_y0 | inner-ring | 1.056 | 0.73 | 4,4 | 99.4 % | 51.8 % | 0.0 % | 0.8 % | 0.0 % | 0.68/0.79 | 98.2 % | 5.7 % | - |  |
| 1870 | x-25_y-5 | river-forest | 1.056 | 0.60 | 0,-4 | 99.7 % | 45.2 % | 0.0 % | 0.0 % | 0.0 % | - | 99.8 % | 0.1 % | - |  |
| 1871 | x9_y-7 | outer | 1.055 | 0.85 | 4,4 | 100.0 % | 45.5 % | 0.0 % | 1.1 % | 0.0 % | 0.83/0.84 | 99.8 % | 3.3 % | - |  |
| 1872 | x2_y-9 | river-forest | 1.055 | 0.74 | 4,4 | 99.4 % | 45.9 % | 0.0 % | 0.4 % | 0.0 % | 0.79/0.90 | 98.5 % | 15.8 % | - |  |
| 1873 | x29_y-1 | inner-ring | 1.054 | 0.75 | 4,4 | 99.2 % | 50.3 % | 0.0 % | 0.8 % | 0.0 % | 0.84/0.92 | 98.8 % | 5.4 % | - |  |
| 1874 | x-61_y4 | south-strip | 1.053 | -0.04 | 32,32 | 25.0 % | 27.8 % | 0.0 % | 46.3 % | 0.0 % | - | 44.7 % | 0.0 % | - |  |
| 1875 | x-28_y-6 | river-forest | 1.052 | 0.76 | 0,-4 | 100.0 % | 44.8 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | 0.0 % | - |  |
| 1876 | x38_y-2 | river-forest | 1.052 | 0.85 | 4,4 | 99.6 % | 54.3 % | 0.0 % | 0.3 % | 0.0 % | 0.81/0.93 | 97.6 % | 0.8 % | - |  |
| 1877 | x6_y-4 | inner-ring | 1.052 | 0.80 | 4,4 | 99.5 % | 41.3 % | 0.0 % | 3.1 % | 0.0 % | 0.81/0.89 | 98.5 % | 32.2 % | - |  |
| 1878 | x-37_y-3 | inner-ring | 1.052 | 0.84 | 4,4 | 99.7 % | 49.5 % | 0.0 % | 1.1 % | 0.0 % | 0.80/0.93 | 99.0 % | 11.6 % | - |  |
| 1879 | x-30_y-3 | inner-ring | 1.051 | 0.82 | 4,4 | 98.8 % | 48.3 % | 0.0 % | 0.6 % | 0.0 % | 0.83/0.91 | 95.1 % | 17.8 % | - |  |
| 1880 | x-63_y4 | south-strip | 1.051 | -0.02 | 24,32 | 31.1 % | 28.7 % | 0.1 % | 41.3 % | 0.0 % | - | 45.4 % | 0.0 % | - |  |
| 1881 | x-56_y0 | south-strip | 1.051 | 0.72 | 4,4 | 99.4 % | 52.6 % | 0.0 % | 0.8 % | 0.0 % | 0.75/0.93 | 99.1 % | 10.0 % | - |  |
| 1882 | x11_y-2 | inner-ring | 1.051 | 0.66 | 4,4 | 99.9 % | 50.4 % | 0.0 % | 1.0 % | 0.0 % | 0.81/0.92 | 99.7 % | 5.8 % | - |  |
| 1883 | x-38_y0 | inner-ring | 1.050 | 0.71 | 4,4 | 99.6 % | 51.0 % | 0.0 % | 1.9 % | 0.0 % | 0.81/0.93 | 99.0 % | 11.3 % | - |  |
| 1884 | x5_y0 | inner-ring | 1.050 | 0.66 | 4,4 | 99.6 % | 50.5 % | 0.0 % | 1.8 % | 0.0 % | 0.78/0.88 | 100.0 % | 7.7 % | - |  |
| 1885 | x15_y0 | inner-ring | 1.049 | 0.73 | 4,4 | 99.7 % | 50.6 % | 0.0 % | 0.4 % | 0.0 % | 0.72/0.77 | 98.1 % | 0.7 % | - |  |
| 1886 | x-48_y3 | south-strip | 1.048 | 0.14 | 32,0 | 21.8 % | 23.5 % | 0.0 % | 26.5 % | 0.0 % | - | 45.2 % | 0.0 % | - |  |
| 1887 | x-31_y-4 | inner-ring | 1.048 | 0.79 | 4,4 | 98.8 % | 46.0 % | 0.0 % | 0.9 % | 0.0 % | 0.76/0.85 | 94.8 % | 26.7 % | - |  |
| 1888 | x-2_y-1 | centro | 1.047 | 0.64 | 4,8 | 97.5 % | 45.0 % | 0.0 % | 1.8 % | 0.0 % | 0.73/0.74 | 96.5 % | 25.4 % | - |  |
| 1889 | x-9_y-6 | inner-ring | 1.047 | 0.77 | 0,4 | 99.7 % | 45.3 % | 0.0 % | 1.3 % | 0.0 % | 0.86/0.92 | 99.3 % | 13.9 % | - |  |
| 1890 | x6_y-1 | inner-ring | 1.046 | 0.86 | 4,4 | 99.6 % | 47.6 % | 0.0 % | 1.4 % | 0.0 % | 0.84/0.88 | 99.3 % | 8.1 % | - |  |
| 1891 | x18_y-1 | inner-ring | 1.046 | 0.73 | 0,4 | 98.8 % | 55.8 % | 0.0 % | 0.9 % | 0.0 % | 0.82/0.91 | 97.6 % | 1.1 % | - |  |
| 1892 | x-55_y2 | south-strip | 1.044 | 0.76 | 0,4 | 99.9 % | 48.9 % | 0.0 % | 0.4 % | 0.0 % | 0.90/0.96 | 99.9 % | 2.3 % | - |  |
| 1893 | x3_y-8 | inner-ring | 1.044 | 0.85 | 4,4 | 99.7 % | 44.8 % | 0.0 % | 0.4 % | 0.0 % | 0.83/0.88 | 99.4 % | 10.5 % | - |  |
| 1894 | x-9_y-5 | sonhos-boca | 1.042 | 0.69 | 4,4 | 99.7 % | 45.2 % | 0.0 % | 0.5 % | 0.0 % | 0.77/0.86 | 99.5 % | 14.7 % | - |  |
| 1895 | x-28_y-1 | inner-ring | 1.042 | 0.73 | 4,4 | 99.9 % | 46.6 % | 0.0 % | 0.3 % | 0.0 % | 0.75/0.90 | 100.0 % | 15.1 % | - |  |
| 1896 | x-39_y1 | inner-ring | 1.040 | 0.69 | 4,4 | 99.7 % | 48.4 % | 0.0 % | 1.1 % | 0.0 % | 0.84/0.95 | 100.0 % | 12.4 % | - |  |
| 1897 | x17_y-1 | inner-ring | 1.040 | 0.77 | 4,4 | 98.5 % | 55.6 % | 0.0 % | 1.1 % | 0.0 % | 0.77/0.85 | 99.1 % | 1.7 % | - |  |
| 1898 | x31_y-2 | river-forest | 1.040 | 0.76 | 4,4 | 99.9 % | 53.9 % | 0.0 % | 0.6 % | 0.0 % | 0.72/0.91 | 99.3 % | 7.8 % | - |  |
| 1899 | x6_y-3 | inner-ring | 1.040 | 0.74 | 4,4 | 99.6 % | 47.0 % | 0.0 % | 0.5 % | 0.0 % | 0.83/0.92 | 98.6 % | 14.3 % | - |  |
| 1900 | x-18_y-7 | outer | 1.039 | 0.70 | 4,4 | 99.9 % | 42.0 % | 0.0 % | 1.5 % | 0.0 % | 0.70/0.85 | 98.6 % | 32.5 % | - |  |
| 1901 | x13_y-4 | inner-ring | 1.036 | 0.82 | 4,4 | 99.3 % | 50.7 % | 0.0 % | 0.4 % | 0.0 % | 0.80/0.85 | 96.8 % | 7.4 % | - |  |
| 1902 | x-14_y-3 | inner-ring | 1.035 | 0.47 | 8,8 | 100.0 % | 51.7 % | 0.0 % | 1.7 % | 0.0 % | 0.92/0.95 | 100.0 % | 9.5 % | - |  |
| 1903 | x4_y0 | centro | 1.034 | 0.79 | 4,4 | 98.4 % | 56.1 % | 0.0 % | 0.5 % | 0.0 % | 0.79/0.90 | 97.2 % | 5.4 % | - |  |
| 1904 | x12_y-8 | outer | 1.033 | 0.89 | 4,4 | 99.6 % | 47.5 % | 0.0 % | 0.8 % | 0.0 % | 0.91/0.96 | 97.8 % | 12.7 % | - |  |
| 1905 | x26_y-1 | inner-ring | 1.033 | 0.69 | 0,4 | 99.2 % | 55.1 % | 0.0 % | 1.8 % | 0.0 % | 0.87/0.94 | 98.2 % | 4.2 % | - |  |
| 1906 | x26_y0 | inner-ring | 1.032 | 0.77 | 4,4 | 97.5 % | 60.7 % | 0.0 % | 0.4 % | 0.0 % | 0.77/0.89 | 92.8 % | 10.2 % | - |  |
| 1907 | x-11_y-6 | inner-ring | 1.031 | 0.79 | 4,4 | 99.7 % | 49.8 % | 0.0 % | 1.5 % | 0.0 % | 0.82/0.93 | 99.6 % | 13.1 % | - |  |
| 1908 | x5_y-2 | inner-ring | 1.031 | 0.79 | 4,4 | 99.6 % | 53.0 % | 0.0 % | 0.1 % | 0.0 % | 0.80/0.94 | 99.1 % | 5.8 % | - |  |
| 1909 | x-43_y1 | south-strip | 1.031 | 0.74 | 4,4 | 99.6 % | 49.1 % | 0.0 % | 0.1 % | 0.0 % | 0.83/0.96 | 99.4 % | 12.0 % | - |  |
| 1910 | x10_y-1 | inner-ring | 1.030 | 0.83 | 4,4 | 99.3 % | 54.7 % | 0.0 % | 0.8 % | 0.0 % | 0.78/0.87 | 98.7 % | 2.3 % | - |  |
| 1911 | x27_y0 | inner-ring | 1.030 | 0.75 | 4,4 | 98.2 % | 58.8 % | 0.0 % | 0.6 % | 0.0 % | 0.76/0.86 | 93.5 % | 9.5 % | - |  |
| 1912 | x-10_y-4 | sonhos-boca | 1.029 | 0.69 | 4,4 | 98.5 % | 52.3 % | 0.0 % | 0.3 % | 0.0 % | 0.94/0.97 | 95.0 % | 9.8 % | - |  |
| 1913 | x-23_y-3 | inner-ring | 1.027 | 0.72 | 4,4 | 99.6 % | 50.6 % | 0.0 % | 2.4 % | 0.0 % | 0.80/0.93 | 98.0 % | 22.2 % | - |  |
| 1914 | x-32_y-1 | inner-ring | 1.027 | 0.67 | 4,4 | 100.0 % | 49.4 % | 0.0 % | 2.0 % | 0.0 % | 0.87/0.96 | 100.0 % | 13.2 % | - |  |
| 1915 | x2_y0 | centro | 1.026 | 0.72 | 4,4 | 98.6 % | 56.9 % | 0.0 % | 1.0 % | 0.0 % | 0.79/0.88 | 96.4 % | 6.7 % | - |  |
| 1916 | x-25_y-1 | inner-ring | 1.026 | 0.78 | 4,4 | 97.9 % | 47.3 % | 0.0 % | 1.7 % | 0.0 % | 0.73/0.89 | 94.4 % | 42.8 % | - |  |
| 1917 | x0_y-2 | centro | 1.026 | 0.78 | 4,4 | 98.7 % | 56.4 % | 0.0 % | 1.5 % | 0.0 % | 0.90/0.90 | 95.8 % | 2.2 % | - |  |
| 1918 | x19_y-1 | inner-ring | 1.026 | 0.74 | 4,4 | 98.8 % | 57.5 % | 0.0 % | 0.4 % | 0.0 % | 0.84/0.90 | 95.5 % | 0.7 % | - |  |
| 1919 | x-14_y-5 | inner-ring | 1.024 | 0.81 | 0,4 | 99.9 % | 46.5 % | 0.0 % | 0.1 % | 0.0 % | 0.85/0.92 | 99.7 % | 9.7 % | - |  |
| 1920 | x-14_y-7 | inner-ring | 1.024 | 0.79 | 4,4 | 99.9 % | 49.4 % | 0.0 % | 1.1 % | 0.0 % | 0.87/0.92 | 100.0 % | 6.4 % | - |  |
| 1921 | x-13_y1 | inner-ring | 1.023 | 0.70 | 4,4 | 99.6 % | 50.6 % | 0.1 % | 0.9 % | 0.0 % | 0.79/0.95 | 99.0 % | 18.6 % | - |  |
| 1922 | x18_y-2 | inner-ring | 1.022 | 0.69 | 4,4 | 98.5 % | 56.8 % | 0.0 % | 0.5 % | 0.0 % | 0.81/0.84 | 94.9 % | 3.4 % | - |  |
| 1923 | x33_y-2 | river-forest | 1.022 | 0.75 | 4,4 | 99.9 % | 50.5 % | 0.0 % | 0.5 % | 0.0 % | 0.77/0.81 | 100.0 % | 1.1 % | - |  |
| 1924 | x-27_y-3 | inner-ring | 1.021 | 0.74 | 4,4 | 99.7 % | 43.6 % | 0.0 % | 1.7 % | 0.0 % | 0.90/0.93 | 99.4 % | 20.6 % | - |  |
| 1925 | x-10_y-1 | sonhos-boca | 1.020 | 0.70 | 4,4 | 99.2 % | 53.1 % | 0.0 % | 1.1 % | 0.0 % | 0.87/0.91 | 98.7 % | 4.0 % | - |  |
| 1926 | x13_y-3 | inner-ring | 1.020 | 0.62 | 4,4 | 99.5 % | 51.8 % | 0.0 % | 0.8 % | 0.0 % | 0.79/0.78 | 98.3 % | 0.8 % | - |  |
| 1927 | x-17_y-6 | inner-ring | 1.020 | 0.78 | 4,4 | 98.3 % | 42.7 % | 0.1 % | 1.5 % | 0.0 % | 0.74/0.88 | 97.5 % | 43.8 % | - |  |
| 1928 | x-38_y-1 | inner-ring | 1.020 | 0.78 | 4,4 | 99.9 % | 50.1 % | 0.0 % | 0.9 % | 0.0 % | 0.78/0.90 | 100.0 % | 11.6 % | - |  |
| 1929 | x-10_y-7 | river-forest | 1.019 | 0.79 | 4,4 | 99.7 % | 50.5 % | 0.0 % | 0.6 % | 0.0 % | 0.89/0.96 | 99.3 % | 7.7 % | - |  |
| 1930 | x-33_y-3 | inner-ring | 1.018 | 0.77 | 4,4 | 99.7 % | 47.5 % | 0.0 % | 2.0 % | 0.0 % | 0.81/0.89 | 99.9 % | 18.8 % | - |  |
| 1931 | x-44_y1 | south-strip | 1.018 | 0.76 | 4,4 | 99.0 % | 48.6 % | 0.0 % | 1.1 % | 0.0 % | 0.88/0.96 | 99.3 % | 17.3 % | - |  |
| 1932 | x-12_y-2 | inner-ring | 1.016 | 0.68 | 4,4 | 96.5 % | 55.7 % | 0.0 % | 1.7 % | 0.0 % | 0.71/0.92 | 95.8 % | 34.5 % | - |  |
| 1933 | x13_y-5 | river-forest | 1.015 | 0.78 | 4,4 | 100.0 % | 51.7 % | 0.0 % | 0.8 % | 0.0 % | 0.76/0.88 | 100.0 % | 8.7 % | - |  |
| 1934 | x1_y-9 | river-forest | 1.013 | 0.85 | 4,4 | 99.4 % | 46.8 % | 0.0 % | 0.1 % | 0.0 % | 0.83/0.82 | 98.9 % | 8.9 % | - |  |
| 1935 | x15_y-1 | inner-ring | 1.012 | 0.75 | 4,4 | 99.7 % | 53.9 % | 0.0 % | 0.9 % | 0.0 % | 0.83/0.90 | 99.4 % | 3.4 % | - |  |
| 1936 | x24_y0 | inner-ring | 1.012 | 0.76 | 4,4 | 98.9 % | 57.4 % | 0.0 % | 0.4 % | 0.0 % | 0.72/0.84 | 96.8 % | 6.9 % | - |  |
| 1937 | x-28_y0 | inner-ring | 1.011 | 0.71 | 4,4 | 99.6 % | 46.9 % | 0.0 % | 1.4 % | 0.0 % | 0.82/0.93 | 99.7 % | 22.5 % | - |  |
| 1938 | x-15_y-3 | inner-ring | 1.011 | 0.69 | 8,4 | 99.7 % | 49.8 % | 0.0 % | 0.5 % | 0.0 % | 0.84/0.92 | 99.7 % | 9.7 % | - |  |
| 1939 | x12_y-1 | inner-ring | 1.010 | 0.76 | 4,4 | 99.7 % | 51.8 % | 0.0 % | 0.8 % | 0.0 % | 0.84/0.90 | 98.6 % | 6.8 % | - |  |
| 1940 | x33_y-1 | inner-ring | 1.009 | 0.77 | 4,4 | 100.0 % | 52.9 % | 0.0 % | 0.8 % | 0.0 % | 0.83/0.90 | 100.0 % | 1.8 % | - |  |
| 1941 | x-2_y2 | sonhos-boca | 1.007 | 0.04 | 4,4 | 32.8 % | 39.1 % | 0.0 % | 33.2 % | 0.0 % | - | 48.9 % | 0.8 % | - |  |
| 1942 | x22_y0 | inner-ring | 1.006 | 0.80 | 4,4 | 99.7 % | 55.4 % | 0.0 % | 0.4 % | 0.0 % | 0.70/0.83 | 99.3 % | 4.6 % | - |  |
| 1943 | x31_y-1 | inner-ring | 1.006 | 0.80 | 4,4 | 99.9 % | 54.3 % | 0.0 % | 0.1 % | 0.0 % | 0.80/0.92 | 98.1 % | 6.9 % | - |  |
| 1944 | x-11_y-7 | inner-ring | 1.006 | 0.75 | 4,4 | 99.9 % | 45.0 % | 0.0 % | 1.0 % | 0.0 % | 0.92/0.95 | 99.9 % | 16.6 % | - |  |
| 1945 | x-14_y-4 | inner-ring | 1.006 | 0.73 | 4,4 | 99.5 % | 50.5 % | 0.0 % | 0.1 % | 0.0 % | 0.87/0.92 | 99.8 % | 6.4 % | - |  |
| 1946 | x-40_y-3 | inner-ring | 1.004 | 0.67 | 4,4 | 100.0 % | 49.4 % | 0.0 % | 1.9 % | 0.0 % | 0.78/0.90 | 100.0 % | 20.4 % | - |  |
| 1947 | x12_y0 | inner-ring | 1.003 | 0.82 | 4,4 | 99.1 % | 56.3 % | 0.0 % | 0.6 % | 0.0 % | 0.65/0.80 | 97.4 % | 13.9 % | - |  |
| 1948 | x-13_y-1 | inner-ring | 1.002 | 0.72 | 4,4 | 99.9 % | 53.5 % | 0.0 % | 1.3 % | 0.0 % | 0.93/0.97 | 99.4 % | 3.3 % | - |  |
| 1949 | x-12_y-5 | inner-ring | 1.001 | 0.79 | 4,4 | 99.6 % | 52.5 % | 0.0 % | 2.0 % | 0.0 % | 0.85/0.87 | 98.8 % | 8.5 % | - |  |
| 1950 | x27_y-1 | inner-ring | 1.000 | 0.83 | 4,4 | 99.7 % | 54.8 % | 0.0 % | 0.8 % | 0.0 % | 0.82/0.87 | 98.1 % | 3.3 % | - |  |
| 1951 | x-1_y3 | outer | 1.000 | 0.27 | 28,-24 | 0.0 % | 49.1 % | 0.0 % | 1.0 % | 0.0 % | - | 0.0 % | - | - |  |
| 1952 | x-1_y4 | outer | 1.000 | -0.02 | -20,-12 | 0.0 % | 50.0 % | 0.0 % | 0.0 % | 0.0 % | - | 0.0 % | - | - |  |
| 1953 | x-2_y4 | outer | 1.000 | 0.03 | 4,32 | 0.0 % | 50.0 % | 0.0 % | 0.0 % | 0.0 % | - | 0.0 % | - | - |  |
| 1954 | x-3_y4 | outer | 1.000 | 0.04 | -32,24 | 0.0 % | 50.0 % | 0.0 % | 0.0 % | 0.0 % | - | 0.0 % | - | - |  |
| 1955 | x0_y3 | outer | 1.000 | 0.17 | 28,16 | 0.0 % | 49.1 % | 0.0 % | 1.1 % | 0.0 % | - | 0.0 % | - | - |  |
| 1956 | x0_y4 | outer | 1.000 | 0.07 | 32,28 | 0.0 % | 50.0 % | 0.0 % | 0.0 % | 0.0 % | - | 0.0 % | - | - |  |
| 1957 | x1_y3 | outer | 1.000 | 0.05 | -32,12 | 0.0 % | 49.9 % | 0.0 % | 0.4 % | 0.0 % | - | 0.0 % | - | - |  |
| 1958 | x1_y4 | outer | 1.000 | 0.04 | -32,32 | 0.0 % | 50.0 % | 0.0 % | 0.0 % | 0.0 % | - | 0.0 % | - | - |  |
| 1959 | x2_y3 | outer | 1.000 | 0.01 | -32,16 | 0.0 % | 50.0 % | 0.0 % | 0.0 % | 0.0 % | - | 0.0 % | - | - |  |
| 1960 | x2_y4 | outer | 1.000 | 0.01 | -24,-8 | 0.0 % | 50.0 % | 0.0 % | 0.0 % | 0.0 % | - | 0.0 % | - | - |  |
| 1961 | x-14_y0 | inner-ring | 1.000 | 0.69 | 4,4 | 98.5 % | 53.7 % | 0.0 % | 0.9 % | 0.0 % | 0.77/0.88 | 96.4 % | 20.3 % | - |  |
| 1962 | x-29_y-1 | inner-ring | 0.999 | 0.77 | 0,4 | 100.0 % | 49.5 % | 0.0 % | 0.4 % | 0.0 % | 0.88/0.96 | 100.0 % | 10.9 % | - |  |
| 1963 | x14_y-4 | inner-ring | 0.998 | 0.75 | 0,4 | 99.9 % | 51.5 % | 0.0 % | 0.9 % | 0.0 % | 0.80/0.84 | 99.9 % | 6.1 % | - |  |
| 1964 | x41_y1 | inner-ring | 0.998 | -0.01 | -8,-16 | 40.1 % | 15.3 % | 0.0 % | 42.2 % | 0.0 % | - | 48.8 % | 2.9 % | - |  |
| 1965 | x-25_y0 | inner-ring | 0.997 | 0.76 | 4,4 | 99.9 % | 48.6 % | 0.0 % | 2.3 % | 0.0 % | 0.84/0.89 | 99.7 % | 18.3 % | - |  |
| 1966 | x30_y-1 | inner-ring | 0.997 | 0.81 | 4,4 | 99.7 % | 57.0 % | 0.0 % | 0.4 % | 0.0 % | 0.78/0.90 | 99.1 % | 2.3 % | - |  |
| 1967 | x2_y-8 | inner-ring | 0.997 | 0.85 | 4,4 | 99.9 % | 45.8 % | 0.0 % | 1.1 % | 0.0 % | 0.84/0.87 | 99.8 % | 17.4 % | - |  |
| 1968 | x14_y-5 | river-forest | 0.996 | 0.74 | 4,4 | 99.6 % | 51.8 % | 0.0 % | 0.1 % | 0.0 % | 0.86/0.91 | 97.1 % | 10.3 % | - |  |
| 1969 | x-38_y1 | inner-ring | 0.995 | 0.73 | 4,4 | 99.1 % | 56.2 % | 0.0 % | 0.8 % | 0.0 % | 0.77/0.95 | 99.1 % | 15.3 % | - |  |
| 1970 | x13_y-2 | inner-ring | 0.995 | 0.67 | 4,4 | 99.7 % | 52.0 % | 0.0 % | 1.4 % | 0.0 % | 0.90/0.92 | 99.6 % | 6.9 % | - |  |
| 1971 | x-10_y-6 | inner-ring | 0.994 | 0.73 | 4,4 | 99.2 % | 46.2 % | 0.0 % | 0.8 % | 0.0 % | 0.89/0.95 | 95.9 % | 29.9 % | - |  |
| 1972 | x-1_y2 | centro | 0.993 | -0.03 | -32,32 | 0.5 % | 39.3 % | 0.0 % | 19.0 % | 0.0 % | - | 0.7 % | - | - |  |
| 1973 | x-12_y-7 | inner-ring | 0.993 | 0.71 | 4,4 | 99.5 % | 53.1 % | 0.0 % | 0.0 % | 0.0 % | 0.82/0.88 | 99.0 % | 4.9 % | - |  |
| 1974 | x-1_y-2 | centro | 0.992 | 0.81 | 4,4 | 99.6 % | 55.1 % | 0.0 % | 0.5 % | 0.0 % | 0.85/0.90 | 98.8 % | 2.3 % | - |  |
| 1975 | x2_y2 | centro | 0.992 | 0.06 | -32,-32 | 36.4 % | 43.9 % | 0.0 % | 28.1 % | 0.0 % | - | 50.8 % | 0.0 % | - |  |
| 1976 | x-26_y-4 | inner-ring | 0.991 | 0.82 | 4,4 | 99.7 % | 45.3 % | 0.0 % | 0.9 % | 0.0 % | 0.83/0.85 | 99.2 % | 19.9 % | - |  |
| 1977 | x-10_y-5 | sonhos-boca | 0.990 | 0.81 | 4,4 | 98.9 % | 51.3 % | 0.0 % | 0.6 % | 0.0 % | 0.80/0.85 | 98.7 % | 13.9 % | - |  |
| 1978 | x21_y0 | inner-ring | 0.990 | 0.71 | 4,4 | 99.5 % | 56.8 % | 0.0 % | 0.6 % | 0.0 % | 0.72/0.80 | 98.0 % | 4.0 % | - |  |
| 1979 | x20_y2 | inner-ring | 0.990 | 0.04 | -32,32 | 21.9 % | 23.6 % | 0.0 % | 41.7 % | 0.0 % | - | 51.0 % | 0.0 % | - |  |
| 1980 | x35_y2 | outer | 0.989 | 0.04 | 28,0 | 25.8 % | 26.6 % | 0.0 % | 34.2 % | 0.0 % | - | 51.1 % | 0.0 % | - |  |
| 1981 | x-17_y-3 | inner-ring | 0.988 | 0.54 | 8,12 | 100.0 % | 50.7 % | 0.0 % | 3.2 % | 0.0 % | 0.94/0.96 | 99.0 % | 18.1 % | - |  |
| 1982 | x7_y-1 | inner-ring | 0.988 | 0.81 | 4,4 | 99.9 % | 54.1 % | 0.0 % | 1.4 % | 0.0 % | 0.85/0.95 | 99.8 % | 10.1 % | - |  |
| 1983 | x-31_y1 | inner-ring | 0.987 | 0.76 | 4,4 | 99.7 % | 49.1 % | 0.0 % | 2.7 % | 0.0 % | 0.87/0.95 | 99.7 % | 25.0 % | - |  |
| 1984 | x3_y0 | centro | 0.986 | 0.64 | 4,4 | 97.4 % | 55.6 % | 0.0 % | 0.8 % | 0.0 % | 0.86/0.92 | 90.7 % | 29.5 % | - |  |
| 1985 | x-31_y-3 | inner-ring | 0.986 | 0.70 | 4,4 | 99.7 % | 46.3 % | 0.0 % | 0.6 % | 0.0 % | 0.72/0.85 | 97.8 % | 31.8 % | - |  |
| 1986 | x-20_y-3 | inner-ring | 0.984 | 0.74 | 4,4 | 99.7 % | 44.9 % | 0.0 % | 2.0 % | 0.0 % | 0.78/0.82 | 98.9 % | 29.9 % | - |  |
| 1987 | x8_y0 | inner-ring | 0.983 | 0.82 | 4,4 | 99.9 % | 51.7 % | 0.0 % | 1.0 % | 0.0 % | 0.85/0.89 | 99.0 % | 10.4 % | - |  |
| 1988 | x-42_y1 | inner-ring | 0.983 | 0.72 | 4,4 | 100.0 % | 53.2 % | 0.0 % | 0.9 % | 0.0 % | 0.81/0.92 | 100.0 % | 11.7 % | - |  |
| 1989 | x-12_y1 | inner-ring | 0.982 | 0.71 | 4,4 | 99.7 % | 56.3 % | 0.0 % | 0.1 % | 0.0 % | 0.80/0.93 | 99.6 % | 6.5 % | - |  |
| 1990 | x-11_y1 | inner-ring | 0.982 | 0.83 | 4,4 | 99.5 % | 54.9 % | 0.0 % | 0.3 % | 0.0 % | 0.83/0.92 | 99.6 % | 6.8 % | - |  |
| 1991 | x-16_y0 | inner-ring | 0.982 | 0.67 | 4,8 | 99.5 % | 55.7 % | 0.0 % | 1.3 % | 0.0 % | 0.70/0.86 | 99.2 % | 16.5 % | - |  |
| 1992 | x-30_y0 | inner-ring | 0.981 | 0.74 | 4,4 | 99.6 % | 49.8 % | 0.0 % | 0.4 % | 0.0 % | 0.89/0.98 | 99.8 % | 17.0 % | - |  |
| 1993 | x-23_y-4 | inner-ring | 0.981 | 0.86 | 4,4 | 99.0 % | 50.8 % | 0.0 % | 1.1 % | 0.0 % | 0.86/0.91 | 98.8 % | 18.6 % | - |  |
| 1994 | x-17_y0 | inner-ring | 0.979 | 0.61 | 4,4 | 99.3 % | 45.9 % | 0.0 % | 1.0 % | 0.0 % | 0.74/0.90 | 99.8 % | 36.3 % | - |  |
| 1995 | x-16_y-7 | inner-ring | 0.979 | 0.79 | 4,4 | 98.9 % | 43.6 % | 0.0 % | 0.9 % | 0.0 % | 0.85/0.94 | 95.6 % | 42.8 % | - |  |
| 1996 | x5_y-1 | inner-ring | 0.978 | 0.78 | 4,4 | 97.5 % | 57.6 % | 0.1 % | 0.8 % | 0.0 % | 0.81/0.84 | 92.7 % | 21.0 % | - |  |
| 1997 | x6_y0 | inner-ring | 0.977 | 0.76 | 4,4 | 99.0 % | 50.7 % | 0.1 % | 0.6 % | 0.0 % | 0.90/0.90 | 98.1 % | 14.6 % | - |  |
| 1998 | x-40_y1 | inner-ring | 0.976 | 0.77 | 4,4 | 99.4 % | 55.7 % | 0.0 % | 0.6 % | 0.0 % | 0.77/0.96 | 99.3 % | 18.9 % | - |  |
| 1999 | x-19_y-1 | inner-ring | 0.976 | 0.77 | 4,4 | 99.6 % | 52.6 % | 0.0 % | 1.1 % | 0.0 % | 0.88/0.90 | 99.3 % | 9.3 % | - |  |
| 2000 | x-16_y-4 | inner-ring | 0.975 | 0.83 | 4,4 | 98.9 % | 49.1 % | 0.0 % | 2.2 % | 0.0 % | 0.89/0.90 | 95.8 % | 29.1 % | - |  |
| 2001 | x14_y-3 | inner-ring | 0.975 | 0.82 | 4,4 | 99.7 % | 54.2 % | 0.0 % | 0.9 % | 0.0 % | 0.86/0.71 | 99.7 % | 1.9 % | - |  |
| 2002 | x15_y-3 | inner-ring | 0.973 | 0.81 | 0,4 | 99.7 % | 57.3 % | 0.0 % | 0.3 % | 0.0 % | 0.80/0.85 | 98.7 % | 0.7 % | - |  |
| 2003 | x-19_y0 | inner-ring | 0.972 | 0.81 | 4,4 | 98.6 % | 50.1 % | 0.0 % | 0.1 % | 0.0 % | 0.77/0.92 | 99.0 % | 28.3 % | - |  |
| 2004 | x3_y-2 | centro | 0.972 | 0.73 | 4,4 | 99.9 % | 59.4 % | 0.0 % | 0.5 % | 0.0 % | 0.81/0.93 | 99.6 % | 2.5 % | - |  |
| 2005 | x1_y0 | centro | 0.972 | 0.78 | 4,4 | 97.3 % | 53.1 % | 0.0 % | 1.5 % | 0.0 % | 0.86/0.91 | 95.4 % | 30.5 % | - |  |
| 2006 | x-18_y-1 | inner-ring | 0.971 | 0.74 | 4,4 | 99.7 % | 54.5 % | 0.0 % | 0.4 % | 0.0 % | 0.88/0.94 | 99.9 % | 6.1 % | - |  |
| 2007 | x34_y2 | outer | 0.969 | 0.04 | 28,-16 | 30.0 % | 30.2 % | 0.0 % | 24.6 % | 0.0 % | - | 53.1 % | 0.0 % | - |  |
| 2008 | x-10_y1 | sonhos-boca | 0.967 | 0.73 | 4,4 | 99.7 % | 57.7 % | 0.0 % | 0.4 % | 0.0 % | 0.83/0.93 | 98.9 % | 6.1 % | - |  |
| 2009 | x8_y-3 | inner-ring | 0.963 | 0.75 | 4,4 | 98.2 % | 47.6 % | 0.1 % | 1.5 % | 0.0 % | 0.72/0.83 | 96.5 % | 44.5 % | - |  |
| 2010 | x-26_y-3 | inner-ring | 0.962 | 0.75 | 4,4 | 100.0 % | 51.5 % | 0.0 % | 4.3 % | 0.0 % | 0.95/0.98 | 100.0 % | 24.9 % | - |  |
| 2011 | x-13_y-4 | inner-ring | 0.961 | 0.70 | 4,4 | 99.5 % | 56.4 % | 0.0 % | 1.0 % | 0.0 % | 0.80/0.91 | 98.9 % | 14.1 % | - |  |
| 2012 | x-15_y-2 | inner-ring | 0.961 | 0.82 | 4,4 | 99.5 % | 55.6 % | 0.0 % | 0.5 % | 0.0 % | 0.90/0.93 | 98.2 % | 7.7 % | - |  |
| 2013 | x-1_y-1 | centro | 0.961 | 0.77 | 4,4 | 100.0 % | 54.6 % | 0.0 % | 1.3 % | 0.0 % | 0.79/0.83 | 100.0 % | 8.1 % | - |  |
| 2014 | x11_y-1 | inner-ring | 0.960 | 0.70 | 4,8 | 99.9 % | 52.9 % | 0.0 % | 0.8 % | 0.0 % | 0.84/0.93 | 99.8 % | 15.0 % | - |  |
| 2015 | x14_y-2 | inner-ring | 0.960 | 0.77 | 4,4 | 100.0 % | 56.1 % | 0.0 % | 1.5 % | 0.0 % | 0.88/0.78 | 100.0 % | 1.9 % | - |  |
| 2016 | x-34_y1 | inner-ring | 0.959 | 0.79 | 4,4 | 98.1 % | 47.5 % | 0.0 % | 0.5 % | 0.0 % | 0.69/0.86 | 96.5 % | 46.9 % | - |  |
| 2017 | x-23_y-1 | inner-ring | 0.958 | 0.75 | 4,4 | 99.9 % | 53.6 % | 0.0 % | 2.0 % | 0.0 % | 0.88/0.96 | 100.0 % | 17.4 % | - |  |
| 2018 | x8_y-4 | inner-ring | 0.957 | 0.77 | 4,4 | 100.0 % | 54.1 % | 0.0 % | 0.9 % | 0.0 % | 0.85/0.95 | 100.0 % | 13.9 % | - |  |
| 2019 | x-13_y-3 | inner-ring | 0.957 | 0.67 | 0,4 | 98.5 % | 53.9 % | 0.0 % | 0.8 % | 0.0 % | 0.88/0.94 | 97.1 % | 21.9 % | - |  |
| 2020 | x-36_y0 | inner-ring | 0.956 | 0.79 | 4,4 | 99.9 % | 51.9 % | 0.0 % | 1.3 % | 0.0 % | 0.78/0.83 | 99.7 % | 15.9 % | - |  |
| 2021 | x-12_y-6 | inner-ring | 0.955 | 0.75 | 4,4 | 99.6 % | 52.5 % | 0.0 % | 0.5 % | 0.0 % | 0.87/0.90 | 98.6 % | 13.6 % | - |  |
| 2022 | x8_y-5 | river-forest | 0.955 | 0.79 | 4,4 | 99.9 % | 52.0 % | 0.0 % | 0.4 % | 0.0 % | 0.87/0.95 | 99.9 % | 14.8 % | - |  |
| 2023 | x-29_y0 | inner-ring | 0.953 | 0.84 | 4,4 | 99.6 % | 49.2 % | 0.0 % | 0.3 % | 0.0 % | 0.86/0.94 | 98.6 % | 24.9 % | - |  |
| 2024 | x-30_y-1 | inner-ring | 0.950 | 0.79 | 4,4 | 99.2 % | 52.8 % | 0.0 % | 0.4 % | 0.0 % | 0.80/0.95 | 99.0 % | 26.7 % | - |  |
| 2025 | x-10_y-2 | sonhos-boca | 0.949 | 0.64 | 8,4 | 99.9 % | 56.2 % | 0.0 % | 1.4 % | 0.0 % | 0.93/0.93 | 99.8 % | 4.2 % | - |  |
| 2026 | x14_y0 | inner-ring | 0.949 | 0.78 | 4,4 | 100.0 % | 56.0 % | 0.0 % | 0.1 % | 0.0 % | 0.83/0.85 | 100.0 % | 0.8 % | - |  |
| 2027 | x-39_y-3 | inner-ring | 0.948 | 0.79 | 4,4 | 99.9 % | 50.6 % | 0.0 % | 0.8 % | 0.0 % | 0.76/0.84 | 99.6 % | 22.0 % | - |  |
| 2028 | x-18_y-3 | inner-ring | 0.948 | 0.66 | 4,8 | 99.6 % | 53.2 % | 0.0 % | 1.8 % | 0.0 % | 0.95/0.95 | 99.1 % | 14.9 % | - |  |
| 2029 | x9_y-3 | inner-ring | 0.948 | 0.75 | 0,4 | 99.6 % | 53.2 % | 0.0 % | 0.3 % | 0.0 % | 0.74/0.83 | 99.0 % | 16.9 % | - |  |
| 2030 | x20_y-1 | inner-ring | 0.947 | 0.78 | 4,4 | 99.9 % | 56.7 % | 0.0 % | 0.1 % | 0.0 % | 0.86/0.88 | 100.0 % | 0.6 % | - |  |
| 2031 | x-21_y0 | inner-ring | 0.946 | 0.75 | 4,4 | 99.3 % | 53.2 % | 0.0 % | 1.1 % | 0.0 % | 0.81/0.87 | 99.3 % | 19.5 % | - |  |
| 2032 | x-26_y-1 | inner-ring | 0.946 | 0.71 | 4,4 | 99.9 % | 54.0 % | 0.0 % | 2.5 % | 0.0 % | 0.84/0.93 | 100.0 % | 23.1 % | - |  |
| 2033 | x-30_y1 | inner-ring | 0.945 | 0.80 | 4,4 | 99.7 % | 46.8 % | 0.1 % | 1.1 % | 0.0 % | 0.81/0.94 | 99.7 % | 37.1 % | - |  |
| 2034 | x-3_y3 | outer | 0.945 | 0.05 | -32,-28 | 6.4 % | 53.2 % | 0.0 % | 0.0 % | 0.0 % | - | 5.5 % | - | - |  |
| 2035 | x-57_y4 | south-strip | 0.944 | 0.05 | -32,-8 | 23.4 % | 27.9 % | 0.0 % | 32.5 % | 0.0 % | - | 55.6 % | 0.1 % | - |  |
| 2036 | x16_y-1 | inner-ring | 0.943 | 0.68 | 4,4 | 100.0 % | 58.4 % | 0.0 % | 1.4 % | 0.0 % | 0.87/0.86 | 100.0 % | 0.3 % | - |  |
| 2037 | x38_y1 | inner-ring | 0.942 | 0.06 | 4,32 | 38.0 % | 14.8 % | 0.3 % | 39.7 % | 0.0 % | 0.50/0.66 | 53.2 % | 7.3 % | - |  |
| 2038 | x4_y-2 | centro | 0.940 | 0.76 | 4,4 | 99.6 % | 55.9 % | 0.0 % | 1.0 % | 0.0 % | 0.81/0.87 | 99.8 % | 12.4 % | - |  |
| 2039 | x12_y-7 | outer | 0.938 | 0.82 | 4,4 | 100.0 % | 51.0 % | 0.0 % | 0.4 % | 0.0 % | 0.76/0.94 | 100.0 % | 30.4 % | - |  |
| 2040 | x-10_y0 | sonhos-boca | 0.937 | 0.75 | 4,4 | 98.9 % | 56.0 % | 0.0 % | 0.9 % | 0.0 % | 0.85/0.92 | 98.8 % | 18.3 % | - |  |
| 2041 | x-14_y-8 | inner-ring | 0.936 | 0.77 | 4,4 | 98.5 % | 52.6 % | 0.0 % | 2.2 % | 0.0 % | 0.92/0.92 | 97.2 % | 28.4 % | - |  |
| 2042 | x-15_y-1 | inner-ring | 0.935 | 0.82 | 4,4 | 99.6 % | 57.4 % | 0.0 % | 0.6 % | 0.0 % | 0.91/0.88 | 98.4 % | 5.5 % | - |  |
| 2043 | x-32_y-3 | inner-ring | 0.934 | 0.70 | 4,4 | 99.3 % | 48.0 % | 0.1 % | 0.8 % | 0.0 % | 0.76/0.83 | 98.7 % | 34.2 % | - |  |
| 2044 | x40_y1 | inner-ring | 0.932 | -0.04 | -28,32 | 41.0 % | 18.0 % | 0.0 % | 37.8 % | 0.0 % | 1.00/0.88 | 55.6 % | 2.3 % | - |  |
| 2045 | x-24_y-3 | inner-ring | 0.929 | 0.72 | 0,4 | 99.7 % | 51.4 % | 0.0 % | 1.4 % | 0.0 % | 0.78/0.85 | 98.7 % | 28.1 % | - |  |
| 2046 | x3_y-1 | centro | 0.928 | 0.82 | 4,4 | 99.1 % | 57.0 % | 0.0 % | 0.9 % | 0.0 % | 0.87/0.88 | 99.6 % | 9.3 % | - |  |
| 2047 | x-4_y3 | sonhos-boca | 0.926 | 0.22 | 4,4 | 44.1 % | 54.6 % | 0.0 % | 14.2 % | 0.0 % | - | 55.7 % | 3.3 % | - |  |
| 2048 | x-14_y-1 | inner-ring | 0.924 | 0.73 | 4,4 | 99.9 % | 58.4 % | 0.0 % | 1.4 % | 0.0 % | 0.89/0.97 | 99.8 % | 12.4 % | - |  |
| 2049 | x-4_y4 | outer | 0.924 | 0.08 | 32,-28 | 8.5 % | 54.7 % | 0.0 % | 0.0 % | 0.0 % | - | 7.6 % | - | - |  |
| 2050 | x10_y-3 | inner-ring | 0.924 | 0.85 | 4,4 | 99.3 % | 47.3 % | 0.0 % | 0.6 % | 0.0 % | 0.82/0.88 | 99.3 % | 33.8 % | - |  |
| 2051 | x-13_y-2 | inner-ring | 0.923 | 0.71 | 4,4 | 99.7 % | 55.7 % | 0.0 % | 0.4 % | 0.0 % | 0.92/0.93 | 99.8 % | 7.8 % | - |  |
| 2052 | x13_y-6 | river-forest | 0.922 | 0.73 | 4,4 | 100.0 % | 51.7 % | 0.0 % | 0.9 % | 0.0 % | 0.90/0.88 | 100.0 % | 15.7 % | - |  |
| 2053 | x-19_y-4 | inner-ring | 0.922 | 0.87 | 4,4 | 99.0 % | 49.8 % | 0.0 % | 1.9 % | 0.0 % | 0.88/0.90 | 97.4 % | 34.9 % | - |  |
| 2054 | x-2_y3 | outer | 0.921 | 0.11 | 16,24 | 8.9 % | 54.5 % | 0.0 % | 0.0 % | 0.0 % | - | 7.9 % | - | - |  |
| 2055 | x25_y3 | outer | 0.921 | 0.06 | -12,-24 | 32.7 % | 32.3 % | 0.0 % | 27.4 % | 0.0 % | - | 57.9 % | 0.0 % | - |  |
| 2056 | x25_y0 | inner-ring | 0.919 | 0.81 | 4,4 | 98.0 % | 61.4 % | 0.0 % | 0.0 % | 0.0 % | 0.81/0.85 | 94.6 % | 15.6 % | - |  |
| 2057 | x9_y-2 | inner-ring | 0.919 | 0.67 | 4,4 | 100.0 % | 58.1 % | 0.0 % | 2.0 % | 0.0 % | 0.95/0.94 | 100.0 % | 8.2 % | - |  |
| 2058 | x-39_y-1 | inner-ring | 0.918 | 0.72 | 4,4 | 99.7 % | 55.2 % | 0.0 % | 1.8 % | 0.0 % | 0.89/0.92 | 99.8 % | 18.5 % | - |  |
| 2059 | x10_y-2 | inner-ring | 0.915 | 0.77 | 4,4 | 99.7 % | 57.1 % | 0.0 % | 1.0 % | 0.0 % | 0.84/0.81 | 99.7 % | 8.6 % | - |  |
| 2060 | x20_y-2 | inner-ring | 0.915 | 0.58 | 4,4 | 100.0 % | 60.4 % | 0.0 % | 1.3 % | 0.0 % | 0.93/0.86 | 100.0 % | 1.4 % | - |  |
| 2061 | x20_y0 | inner-ring | 0.914 | 0.67 | 4,4 | 99.7 % | 58.8 % | 0.0 % | 0.0 % | 0.0 % | 0.81/0.86 | 99.0 % | 8.2 % | - |  |
| 2062 | x17_y-2 | inner-ring | 0.912 | 0.72 | 4,4 | 98.9 % | 55.9 % | 0.0 % | 0.4 % | 0.0 % | 0.88/0.87 | 96.6 % | 18.5 % | - |  |
| 2063 | x19_y-2 | inner-ring | 0.910 | 0.75 | 4,4 | 100.0 % | 61.5 % | 0.0 % | 1.0 % | 0.0 % | 0.92/0.86 | 99.2 % | 0.6 % | - |  |
| 2064 | x21_y-1 | inner-ring | 0.909 | 0.73 | 4,4 | 100.0 % | 60.5 % | 0.0 % | 0.1 % | 0.0 % | 0.85/0.89 | 100.0 % | 1.0 % | - |  |
| 2065 | x-60_y4 | south-strip | 0.907 | 0.08 | 8,-12 | 29.7 % | 28.6 % | 0.0 % | 43.1 % | 0.0 % | - | 59.3 % | 0.0 % | - |  |
| 2066 | x-14_y-2 | inner-ring | 0.906 | 0.68 | 4,4 | 100.0 % | 55.8 % | 0.0 % | 0.9 % | 0.0 % | 0.95/0.92 | 100.0 % | 10.7 % | - |  |
| 2067 | x-24_y0 | inner-ring | 0.903 | 0.72 | 4,4 | 99.3 % | 54.0 % | 0.0 % | 1.7 % | 0.0 % | 0.92/0.94 | 99.2 % | 24.7 % | - |  |
| 2068 | x30_y2 | inner-ring | 0.903 | 0.08 | 16,20 | 30.7 % | 31.9 % | 0.0 % | 26.2 % | 0.0 % | - | 59.7 % | 0.0 % | - |  |
| 2069 | x-58_y4 | south-strip | 0.902 | 0.06 | 28,32 | 39.4 % | 39.0 % | 0.0 % | 24.4 % | 0.0 % | - | 59.8 % | 0.0 % | - |  |
| 2070 | x7_y-9 | outer | 0.900 | 0.79 | 0,0 | 96.4 % | 52.3 % | 0.0 % | 0.1 % | 0.0 % | 0.90/0.85 | 93.5 % | 43.4 % | - |  |
| 2071 | x-47_y3 | south-strip | 0.899 | 0.14 | 32,28 | 40.4 % | 34.2 % | 0.0 % | 28.9 % | 0.0 % | - | 60.1 % | 0.0 % | - |  |
| 2072 | x-27_y0 | inner-ring | 0.898 | 0.81 | 4,4 | 99.7 % | 53.5 % | 0.0 % | 0.1 % | 0.0 % | 0.88/0.95 | 99.8 % | 22.6 % | - |  |
| 2073 | x14_y2 | inner-ring | 0.898 | 0.06 | 24,32 | 26.2 % | 26.0 % | 0.0 % | 45.4 % | 0.0 % | - | 60.2 % | 0.0 % | - |  |
| 2074 | x15_y-2 | inner-ring | 0.897 | 0.76 | 4,4 | 100.0 % | 60.5 % | 0.0 % | 0.1 % | 0.0 % | 0.88/0.80 | 99.4 % | 1.4 % | - |  |
| 2075 | x-17_y-1 | inner-ring | 0.891 | 0.74 | 4,4 | 99.9 % | 51.3 % | 0.0 % | 1.1 % | 0.0 % | 0.91/0.95 | 99.9 % | 28.0 % | - |  |
| 2076 | x19_y2 | inner-ring | 0.891 | 0.06 | -12,4 | 29.2 % | 29.3 % | 0.0 % | 38.8 % | 0.0 % | - | 60.9 % | 0.0 % | - |  |
| 2077 | x-12_y-1 | inner-ring | 0.890 | 0.78 | 4,4 | 99.9 % | 60.3 % | 0.0 % | 0.8 % | 0.0 % | 0.94/0.94 | 100.0 % | 4.9 % | - |  |
| 2078 | x-9_y1 | sonhos-boca | 0.885 | 0.72 | 4,4 | 99.9 % | 58.1 % | 0.0 % | 0.6 % | 0.0 % | 0.90/0.94 | 99.5 % | 14.2 % | - |  |
| 2079 | x-16_y-1 | inner-ring | 0.883 | 0.83 | 4,4 | 98.1 % | 58.3 % | 0.0 % | 1.0 % | 0.0 % | 0.82/0.90 | 92.1 % | 42.3 % | - |  |
| 2080 | x9_y-4 | inner-ring | 0.881 | 0.84 | 4,4 | 100.0 % | 54.2 % | 0.0 % | 0.3 % | 0.0 % | 0.86/0.95 | 100.0 % | 25.2 % | - |  |
| 2081 | x-22_y0 | inner-ring | 0.879 | 0.77 | 4,4 | 99.7 % | 55.4 % | 0.0 % | 0.9 % | 0.0 % | 0.85/0.92 | 99.8 % | 25.2 % | - |  |
| 2082 | x-13_y2 | inner-ring | 0.877 | 0.53 | 4,4 | 53.3 % | 22.6 % | 0.0 % | 15.4 % | 0.0 % | 0.53/0.83 | 69.7 % | 14.9 % | - |  |
| 2083 | x-20_y-1 | inner-ring | 0.874 | 0.81 | 4,4 | 100.0 % | 53.4 % | 0.1 % | 0.8 % | 0.0 % | 0.81/0.88 | 100.0 % | 28.6 % | - |  |
| 2084 | x13_y-7 | outer | 0.872 | 0.72 | 0,4 | 99.7 % | 56.8 % | 0.0 % | 0.6 % | 0.0 % | 0.90/0.89 | 100.0 % | 15.7 % | - |  |
| 2085 | x-64_y4 | south-strip | 0.868 | -0.05 | -32,20 | 32.4 % | 29.2 % | 0.0 % | 44.3 % | 0.0 % | - | 62.1 % | 2.2 % | - |  |
| 2086 | x16_y-2 | inner-ring | 0.867 | 0.78 | 4,4 | 99.9 % | 64.5 % | 0.0 % | 0.4 % | 0.0 % | 0.87/0.84 | 99.4 % | 0.8 % | - |  |
| 2087 | x-11_y-1 | inner-ring | 0.864 | 0.76 | 4,4 | 99.7 % | 57.9 % | 0.0 % | 1.3 % | 0.0 % | 0.93/0.93 | 98.2 % | 21.3 % | - |  |
| 2088 | x11_y0 | inner-ring | 0.853 | 0.76 | 4,4 | 99.0 % | 54.2 % | 0.0 % | 0.1 % | 0.0 % | 0.69/0.87 | 98.1 % | 47.7 % | - |  |
| 2089 | x-26_y0 | inner-ring | 0.852 | 0.75 | 4,4 | 99.9 % | 53.4 % | 0.0 % | 1.1 % | 0.0 % | 0.91/0.93 | 99.9 % | 29.9 % | - |  |
| 2090 | x-59_y4 | south-strip | 0.841 | -0.02 | 32,-32 | 41.5 % | 33.9 % | 0.0 % | 31.1 % | 0.0 % | - | 65.9 % | 0.0 % | - |  |
| 2091 | x6_y-2 | inner-ring | 0.837 | 0.83 | 4,4 | 99.9 % | 56.9 % | 0.0 % | 0.1 % | 0.0 % | 0.91/0.96 | 100.0 % | 25.1 % | - |  |
| 2092 | x4_y-1 | centro | 0.836 | 0.73 | 4,4 | 100.0 % | 63.1 % | 0.0 % | 0.9 % | 0.0 % | 0.83/0.90 | 100.0 % | 17.2 % | - |  |
| 2093 | x-20_y0 | inner-ring | 0.835 | 0.79 | 4,4 | 100.0 % | 56.0 % | 0.0 % | 0.1 % | 0.0 % | 0.82/0.90 | 100.0 % | 28.9 % | - |  |
| 2094 | x-4_y2 | sonhos-boca | 0.830 | 0.57 | 4,4 | 62.0 % | 11.7 % | 0.0 % | 18.8 % | 0.0 % | 0.70/0.91 | 76.4 % | 1.9 % | - |  |
| 2095 | x-7_y2 | sonhos-boca | 0.830 | 0.08 | -20,-32 | 48.3 % | 20.5 % | 0.0 % | 30.5 % | 0.0 % | 1.00/1.00 | 66.9 % | 0.3 % | - |  |
| 2096 | x-28_y2 | inner-ring | 0.826 | 0.13 | -32,-8 | 46.6 % | 44.2 % | 0.0 % | 25.8 % | 0.0 % | - | 67.4 % | 0.0 % | - |  |
| 2097 | x4_y2 | centro | 0.825 | 0.08 | 28,-32 | 51.2 % | 53.5 % | 0.0 % | 23.5 % | 0.0 % | - | 67.5 % | 0.0 % | - |  |
| 2098 | x-21_y-1 | inner-ring | 0.822 | 0.76 | 4,4 | 100.0 % | 54.5 % | 0.0 % | 1.0 % | 0.0 % | 0.90/0.94 | 99.9 % | 35.5 % | - |  |
| 2099 | x-22_y-1 | inner-ring | 0.822 | 0.75 | 4,4 | 100.0 % | 56.5 % | 0.0 % | 2.0 % | 0.0 % | 0.92/0.95 | 99.3 % | 35.3 % | - |  |
| 2100 | x1_y-2 | centro | 0.819 | 0.82 | 4,4 | 98.7 % | 58.3 % | 0.0 % | 0.5 % | 0.0 % | 0.86/0.92 | 97.5 % | 37.6 % | - |  |
| 2101 | x0_y-1 | centro | 0.819 | 0.83 | 4,4 | 100.0 % | 58.0 % | 0.0 % | 1.4 % | 0.0 % | 0.79/0.87 | 100.0 % | 33.9 % | - |  |
| 2102 | x2_y-1 | centro | 0.818 | 0.77 | 4,4 | 99.0 % | 60.3 % | 0.0 % | 0.5 % | 0.0 % | 0.80/0.85 | 98.4 % | 30.2 % | - |  |
| 2103 | x-27_y2 | inner-ring | 0.811 | 0.09 | 28,32 | 39.6 % | 38.6 % | 0.0 % | 31.9 % | 0.0 % | - | 68.9 % | 0.0 % | - |  |
| 2104 | x0_y2 | centro | 0.811 | 0.01 | -32,16 | 10.9 % | 29.7 % | 0.0 % | 43.0 % | 0.0 % | - | 18.9 % | - | - |  |
| 2105 | x-30_y2 | inner-ring | 0.810 | 0.06 | -32,-32 | 52.8 % | 41.0 % | 0.0 % | 24.2 % | 0.0 % | - | 69.0 % | 0.0 % | - |  |
| 2106 | x11_y2 | inner-ring | 0.808 | 0.13 | 24,-4 | 39.6 % | 37.5 % | 0.0 % | 32.6 % | 0.0 % | - | 69.2 % | 0.0 % | - |  |
| 2107 | x-6_y2 | sonhos-boca | 0.803 | 0.12 | 4,16 | 67.4 % | 23.2 % | 0.3 % | 20.3 % | 0.0 % | 0.66/0.93 | 82.1 % | 4.4 % | - |  |
| 2108 | x33_y2 | inner-ring | 0.802 | 0.03 | -32,32 | 43.4 % | 39.2 % | 0.0 % | 22.8 % | 0.0 % | - | 69.8 % | 0.0 % | - |  |
| 2109 | x36_y2 | outer | 0.802 | 0.17 | 28,12 | 45.0 % | 39.6 % | 0.0 % | 16.7 % | 0.0 % | - | 69.8 % | 0.0 % | - |  |
| 2110 | x-56_y4 | south-strip | 0.800 | 0.03 | 32,28 | 35.2 % | 35.8 % | 0.0 % | 43.5 % | 0.0 % | - | 70.0 % | 0.0 % | - |  |
| 2111 | x15_y2 | inner-ring | 0.799 | 0.03 | -28,-32 | 37.0 % | 35.3 % | 0.0 % | 38.4 % | 0.0 % | - | 70.1 % | 0.0 % | - |  |
| 2112 | x1_y2 | centro | 0.798 | 0.06 | -4,-32 | 43.7 % | 43.5 % | 0.0 % | 33.9 % | 0.0 % | - | 70.2 % | 0.0 % | - |  |
| 2113 | x32_y2 | inner-ring | 0.794 | 0.07 | 16,-28 | 43.3 % | 38.2 % | 0.0 % | 22.8 % | 0.0 % | - | 70.6 % | 0.0 % | - |  |
| 2114 | x9_y4 | outer | 0.794 | 0.08 | 32,-32 | 20.4 % | 61.8 % | 0.0 % | 0.1 % | 0.0 % | - | 20.6 % | - | - |  |
| 2115 | x2_y-2 | centro | 0.792 | 0.84 | 4,4 | 99.7 % | 59.8 % | 0.0 % | 0.8 % | 0.0 % | 0.89/0.94 | 99.9 % | 31.5 % | - |  |
| 2116 | x13_y2 | inner-ring | 0.782 | 0.11 | -32,-32 | 40.5 % | 37.7 % | 0.0 % | 31.9 % | 0.0 % | - | 71.8 % | 0.0 % | - |  |
| 2117 | x3_y4 | outer | 0.780 | 0.06 | 4,-24 | 24.4 % | 62.6 % | 0.0 % | 0.0 % | 0.0 % | - | 22.0 % | - | - |  |
| 2118 | x39_y2 | outer | 0.777 | 0.09 | 32,20 | 50.1 % | 43.6 % | 0.0 % | 11.6 % | 0.0 % | - | 72.3 % | 0.0 % | - |  |
| 2119 | x12_y2 | inner-ring | 0.776 | 0.07 | -32,32 | 41.3 % | 38.9 % | 0.0 % | 33.8 % | 0.0 % | - | 72.4 % | 0.0 % | - |  |
| 2120 | x17_y2 | inner-ring | 0.775 | 0.04 | -32,24 | 42.5 % | 40.8 % | 0.0 % | 29.5 % | 0.0 % | - | 72.5 % | 0.0 % | - |  |
| 2121 | x-17_y-4 | inner-ring | 0.775 | 0.83 | 4,4 | 99.9 % | 58.4 % | 0.0 % | 0.4 % | 0.0 % | 0.83/0.89 | 99.3 % | 37.3 % | - |  |
| 2122 | x37_y2 | outer | 0.768 | 0.07 | -32,12 | 50.4 % | 42.8 % | 0.0 % | 17.1 % | 0.0 % | - | 73.2 % | 0.0 % | - |  |
| 2123 | x16_y2 | inner-ring | 0.767 | 0.06 | -32,32 | 45.2 % | 40.6 % | 0.0 % | 25.5 % | 0.0 % | - | 73.3 % | 0.0 % | - |  |
| 2124 | x1_y-1 | centro | 0.763 | 0.85 | 4,4 | 99.9 % | 62.5 % | 0.0 % | 0.1 % | 0.0 % | 0.80/0.89 | 99.9 % | 32.8 % | - |  |
| 2125 | x-49_y3 | south-strip | 0.753 | 0.01 | -24,20 | 58.6 % | 23.9 % | 0.1 % | 25.4 % | 0.0 % | - | 75.2 % | 0.0 % | - |  |
| 2126 | x-18_y-4 | inner-ring | 0.751 | 0.87 | 4,4 | 99.9 % | 58.7 % | 0.0 % | 0.6 % | 0.0 % | 0.87/0.88 | 99.9 % | 36.8 % | - |  |
| 2127 | x-45_y3 | south-strip | 0.749 | 0.14 | 4,-28 | 40.6 % | 37.8 % | 0.0 % | 35.1 % | 0.0 % | - | 75.1 % | 0.0 % | - |  |
| 2128 | x6_y4 | outer | 0.749 | 0.04 | 0,32 | 36.7 % | 67.7 % | 0.0 % | 0.0 % | 0.0 % | - | 25.1 % | - | - |  |
| 2129 | x40_y2 | outer | 0.737 | 0.08 | -28,32 | 54.7 % | 47.7 % | 0.0 % | 13.3 % | 0.0 % | - | 76.3 % | 0.0 % | - |  |
| 2130 | x-50_y3 | south-strip | 0.736 | 0.17 | 4,0 | 62.1 % | 18.3 % | 0.0 % | 24.2 % | 0.0 % | - | 74.8 % | 3.3 % | - |  |
| 2131 | x-29_y2 | inner-ring | 0.729 | 0.10 | 0,-4 | 52.0 % | 38.1 % | 0.0 % | 25.6 % | 0.0 % | - | 77.1 % | 0.0 % | - |  |
| 2132 | x18_y2 | inner-ring | 0.729 | 0.04 | 8,32 | 50.0 % | 45.0 % | 0.0 % | 21.9 % | 0.0 % | - | 77.1 % | 0.0 % | - |  |
| 2133 | x-25_y2 | inner-ring | 0.706 | 0.09 | -32,8 | 48.3 % | 45.6 % | 0.0 % | 33.6 % | 0.0 % | - | 79.4 % | 0.0 % | - |  |
| 2134 | x3_y3 | outer | 0.704 | -0.01 | -32,32 | 30.5 % | 64.5 % | 0.0 % | 0.1 % | 0.0 % | - | 29.6 % | - | - |  |
| 2135 | x-24_y2 | inner-ring | 0.684 | 0.19 | 32,32 | 51.8 % | 48.6 % | 0.0 % | 29.7 % | 0.0 % | - | 81.6 % | 0.0 % | - |  |
| 2136 | x-46_y3 | south-strip | 0.676 | 0.06 | 32,-24 | 62.1 % | 47.3 % | 0.0 % | 27.3 % | 0.0 % | - | 81.5 % | 1.7 % | - |  |
| 2137 | x-23_y2 | inner-ring | 0.673 | 0.10 | 4,12 | 54.5 % | 50.8 % | 0.0 % | 30.7 % | 0.0 % | - | 82.7 % | 0.0 % | - |  |
| 2138 | x-26_y2 | inner-ring | 0.673 | 0.14 | -32,-16 | 55.4 % | 52.6 % | 0.0 % | 25.9 % | 0.0 % | - | 82.7 % | 0.0 % | - |  |
| 2139 | x41_y2 | outer | 0.668 | 0.06 | 12,8 | 65.9 % | 52.6 % | 0.0 % | 7.9 % | 0.0 % | - | 83.2 % | 0.0 % | - |  |
| 2140 | x-14_y2 | inner-ring | 0.658 | 0.26 | 0,0 | 62.4 % | 49.1 % | 0.0 % | 13.5 % | 0.0 % | - | 78.2 % | 12.0 % | - |  |
| 2141 | x8_y4 | outer | 0.656 | 0.01 | 28,32 | 46.3 % | 69.8 % | 0.0 % | 0.0 % | 0.0 % | - | 34.4 % | - | - |  |
| 2142 | x-31_y2 | inner-ring | 0.650 | 0.09 | 32,16 | 54.3 % | 28.8 % | 0.0 % | 30.7 % | 0.0 % | - | 84.9 % | 0.1 % | - |  |
| 2143 | x-44_y3 | south-strip | 0.631 | 0.05 | -28,-32 | 58.7 % | 54.9 % | 0.0 % | 30.7 % | 0.0 % | - | 86.9 % | 0.0 % | - |  |
| 2144 | x10_y2 | inner-ring | 0.626 | 0.10 | 12,-28 | 67.5 % | 62.0 % | 0.0 % | 19.6 % | 0.0 % | - | 87.4 % | 0.0 % | - |  |
| 2145 | x-8_y2 | sonhos-boca | 0.624 | 0.31 | 4,4 | 67.5 % | 30.3 % | 0.0 % | 29.5 % | 0.0 % | 0.77/0.71 | 84.9 % | 5.5 % | - |  |
| 2146 | x-32_y2 | inner-ring | 0.621 | 0.05 | 32,32 | 60.4 % | 23.0 % | 0.0 % | 31.3 % | 0.0 % | - | 85.7 % | 4.4 % | - |  |
| 2147 | x5_y2 | inner-ring | 0.621 | 0.17 | -32,-16 | 70.6 % | 65.9 % | 0.0 % | 15.4 % | 0.0 % | - | 87.9 % | 0.0 % | - |  |
| 2148 | x-22_y2 | inner-ring | 0.611 | 0.06 | 8,32 | 64.1 % | 61.6 % | 0.0 % | 24.2 % | 0.0 % | - | 88.9 % | 0.0 % | - |  |
| 2149 | x-53_y4 | south-strip | 0.611 | 0.03 | 32,-32 | 64.2 % | 61.6 % | 0.0 % | 24.1 % | 0.0 % | - | 88.9 % | 0.0 % | - |  |
| 2150 | x-33_y2 | inner-ring | 0.610 | 0.16 | 0,4 | 64.5 % | 26.1 % | 0.0 % | 28.7 % | 0.0 % | - | 88.8 % | 0.4 % | - |  |
| 2151 | x-24_y-1 | inner-ring | 0.603 | 0.73 | 4,4 | 100.0 % | 56.8 % | 0.0 % | 1.1 % | 0.0 % | 0.90/0.94 | 100.0 % | 74.7 % | - |  |
| 2152 | x6_y2 | inner-ring | 0.602 | 0.09 | 0,-28 | 72.2 % | 67.5 % | 0.0 % | 17.7 % | 0.0 % | - | 89.8 % | 0.0 % | - |  |
| 2153 | x-54_y4 | south-strip | 0.601 | 0.04 | -12,-32 | 68.9 % | 66.7 % | 0.0 % | 20.0 % | 0.0 % | - | 89.9 % | 0.0 % | - |  |
| 2154 | x-55_y4 | south-strip | 0.601 | 0.16 | -4,32 | 63.4 % | 59.5 % | 0.0 % | 27.6 % | 0.0 % | - | 89.9 % | 0.0 % | - |  |
| 2155 | x-51_y3 | south-strip | 0.600 | 0.26 | -32,-12 | 67.7 % | 19.8 % | 0.0 % | 20.5 % | 0.0 % | 0.75/1.00 | 78.1 % | 23.8 % | - |  |
| 2156 | x3_y2 | centro | 0.598 | 0.01 | 8,-12 | 73.6 % | 69.1 % | 0.0 % | 19.0 % | 0.0 % | - | 90.2 % | 0.0 % | - |  |
| 2157 | x-5_y3 | sonhos-boca | 0.596 | 0.10 | 28,4 | 71.6 % | 64.8 % | 0.0 % | 17.3 % | 0.0 % | - | 90.4 % | 0.0 % | - |  |
| 2158 | x-34_y2 | inner-ring | 0.595 | 0.27 | 4,4 | 70.9 % | 30.2 % | 0.0 % | 18.2 % | 0.0 % | - | 89.8 % | 1.4 % | - |  |
| 2159 | x-37_y3 | inner-ring | 0.594 | 0.04 | 32,32 | 75.2 % | 72.6 % | 0.0 % | 12.1 % | 0.0 % | - | 90.6 % | 0.0 % | - |  |
| 2160 | x-42_y3 | inner-ring | 0.593 | 0.04 | -32,32 | 66.7 % | 61.8 % | 0.0 % | 27.7 % | 0.0 % | - | 90.7 % | 0.0 % | - |  |
| 2161 | x-43_y3 | south-strip | 0.589 | -0.04 | 32,-32 | 65.8 % | 60.7 % | 0.0 % | 30.1 % | 0.0 % | - | 91.1 % | 0.0 % | - |  |
| 2162 | x-21_y2 | inner-ring | 0.588 | 0.04 | 8,32 | 68.2 % | 65.1 % | 0.0 % | 24.6 % | 0.0 % | - | 91.2 % | 0.0 % | - |  |
| 2163 | x-36_y3 | inner-ring | 0.574 | 0.10 | -4,32 | 77.9 % | 75.6 % | 0.0 % | 10.7 % | 0.0 % | - | 92.6 % | 0.0 % | - |  |
| 2164 | x-19_y2 | inner-ring | 0.572 | 0.04 | -4,-24 | 72.7 % | 69.7 % | 0.0 % | 21.7 % | 0.0 % | - | 92.8 % | 0.0 % | - |  |
| 2165 | x-52_y4 | south-strip | 0.570 | 0.05 | 32,-12 | 77.5 % | 72.3 % | 0.0 % | 14.0 % | 0.0 % | - | 93.0 % | 0.0 % | - |  |
| 2166 | x9_y2 | inner-ring | 0.570 | 0.08 | -32,-20 | 78.0 % | 74.2 % | 0.0 % | 14.5 % | 0.0 % | - | 93.0 % | 0.0 % | - |  |
| 2167 | x-41_y3 | inner-ring | 0.568 | 0.04 | 32,32 | 71.5 % | 66.6 % | 0.0 % | 23.8 % | 0.0 % | - | 93.2 % | 0.0 % | - |  |
| 2168 | x-15_y2 | inner-ring | 0.567 | 0.02 | 0,-32 | 75.2 % | 71.1 % | 0.0 % | 19.5 % | 0.0 % | - | 93.3 % | 0.0 % | - |  |
| 2169 | x-20_y2 | inner-ring | 0.565 | -0.02 | -28,32 | 72.0 % | 68.2 % | 0.0 % | 24.6 % | 0.0 % | - | 93.5 % | 0.0 % | - |  |
| 2170 | x-18_y2 | inner-ring | 0.562 | 0.07 | -20,-32 | 74.7 % | 71.1 % | 0.0 % | 19.1 % | 0.0 % | - | 93.8 % | 0.0 % | - |  |
| 2171 | x8_y2 | inner-ring | 0.562 | 0.12 | 32,20 | 78.1 % | 75.6 % | 0.0 % | 13.8 % | 0.0 % | - | 93.8 % | 0.0 % | - |  |
| 2172 | x-40_y3 | inner-ring | 0.546 | 0.04 | 32,32 | 78.5 % | 74.2 % | 0.0 % | 18.8 % | 0.0 % | - | 95.4 % | 0.0 % | - |  |
| 2173 | x7_y2 | inner-ring | 0.546 | 0.07 | -32,-32 | 79.1 % | 76.0 % | 0.0 % | 18.5 % | 0.0 % | - | 95.4 % | 0.0 % | - |  |
| 2174 | x-16_y2 | inner-ring | 0.545 | 0.10 | 32,-32 | 80.6 % | 76.4 % | 0.0 % | 15.2 % | 0.0 % | - | 95.5 % | 0.0 % | - |  |
| 2175 | x-17_y2 | inner-ring | 0.544 | 0.03 | 32,32 | 83.4 % | 79.4 % | 0.0 % | 13.8 % | 0.0 % | - | 95.6 % | 0.0 % | - |  |
| 2176 | x-35_y3 | outer | 0.534 | 0.01 | 32,24 | 87.7 % | 86.5 % | 0.0 % | 9.1 % | 0.0 % | - | 96.6 % | 0.0 % | - |  |
| 2177 | x-38_y3 | inner-ring | 0.532 | 0.03 | 12,32 | 84.8 % | 80.9 % | 0.0 % | 14.8 % | 0.0 % | - | 96.8 % | 0.0 % | - |  |
| 2178 | x-11_y-2 | inner-ring | 0.528 | 0.74 | 4,4 | 100.0 % | 62.8 % | 0.0 % | 0.9 % | 0.0 % | 0.93/0.98 | 100.0 % | 77.3 % | - |  |
| 2179 | x-34_y3 | outer | 0.510 | 0.05 | -32,-32 | 94.0 % | 91.0 % | 0.0 % | 6.4 % | 0.0 % | - | 99.0 % | 0.0 % | - |  |
| 2180 | x-6_y3 | outer | 0.506 | 0.09 | -16,-32 | 96.2 % | 91.9 % | 0.0 % | 4.1 % | 0.0 % | - | 99.4 % | 0.0 % | - |  |
| 2181 | x-11_y3 | inner-ring | 0.492 | 0.18 | -20,-28 | 94.5 % | 89.8 % | 0.0 % | 4.0 % | 0.1 % | - | 98.7 % | 7.0 % | - |  |
| 2182 | x31_y2 | inner-ring | 0.439 | 0.07 | -24,32 | 32.8 % | 32.7 % | 0.0 % | 22.3 % | 0.0 % | - | 56.1 % | - | - |  |
| 2183 | x10_y4 | outer | 0.435 | 0.07 | 32,32 | 58.6 % | 75.2 % | 0.0 % | 0.1 % | 0.0 % | - | 56.5 % | - | - |  |
| 2184 | x-35_y2 | inner-ring | 0.376 | 0.36 | 0,0 | 77.2 % | 28.9 % | 0.0 % | 16.1 % | 0.0 % | - | 92.0 % | 40.8 % | - |  |
| 2185 | x26_y3 | outer | 0.339 | 0.01 | -32,32 | 41.8 % | 38.4 % | 0.0 % | 21.2 % | 0.0 % | - | 66.1 % | - | - |  |
| 2186 | x7_y4 | outer | 0.317 | 0.03 | -32,-8 | 79.7 % | 77.1 % | 0.0 % | 0.0 % | 0.0 % | - | 68.3 % | - | - |  |
| 2187 | x38_y2 | outer | 0.306 | 0.07 | 32,32 | 45.9 % | 39.9 % | 0.0 % | 14.5 % | 0.0 % | - | 69.4 % | - | - |  |
| 2188 | x27_y3 | outer | 0.299 | 0.06 | 12,32 | 46.6 % | 41.3 % | 0.0 % | 18.0 % | 0.0 % | - | 70.1 % | - | - |  |
| 2189 | x24_y3 | outer | 0.216 | 0.06 | -32,-28 | 59.3 % | 51.7 % | 0.0 % | 12.8 % | 0.0 % | - | 78.4 % | - | - |  |
| 2190 | x28_y3 | outer | 0.170 | 0.07 | 8,24 | 69.3 % | 52.7 % | 0.0 % | 9.2 % | 0.0 % | - | 83.0 % | - | - |  |
| 2191 | x29_y3 | outer | 0.168 | 0.01 | 12,-32 | 68.4 % | 50.5 % | 0.0 % | 6.0 % | 0.0 % | - | 83.2 % | - | - |  |
| 2192 | x5_y3 | outer | 0.143 | 0.02 | 32,32 | 93.1 % | 83.6 % | 0.0 % | 0.0 % | 0.0 % | - | 85.7 % | - | - |  |
| 2193 | x13_y4 | outer | 0.138 | 0.06 | -32,-4 | 89.6 % | 82.8 % | 0.0 % | 0.0 % | 0.0 % | - | 86.2 % | - | - |  |
| 2194 | x30_y3 | outer | 0.137 | 0.03 | 32,32 | 74.0 % | 54.6 % | 0.0 % | 5.0 % | 0.0 % | - | 86.3 % | - | - |  |
| 2195 | x17_y4 | outer | 0.133 | 0.05 | 20,32 | 89.8 % | 86.5 % | 0.0 % | 0.3 % | 0.0 % | - | 86.7 % | - | - |  |
| 2196 | x12_y4 | outer | 0.121 | 0.07 | -32,24 | 74.0 % | 67.1 % | 0.0 % | 14.8 % | 0.0 % | - | 87.9 % | - | - |  |
| 2197 | x23_y3 | outer | 0.120 | 0.07 | 24,16 | 69.9 % | 61.0 % | 0.0 % | 15.3 % | 0.0 % | - | 88.0 % | - | - |  |
| 2198 | x13_y3 | outer | 0.111 | 0.05 | -32,-32 | 89.9 % | 86.7 % | 0.0 % | 0.1 % | 0.0 % | - | 88.9 % | - | - |  |
| 2199 | x-50_y4 | outer | 0.110 | 0.05 | 4,-28 | 80.1 % | 78.2 % | 0.0 % | 8.8 % | 0.0 % | - | 89.0 % | - | - |  |
| 2200 | x4_y4 | outer | 0.104 | 0.02 | 28,-8 | 93.5 % | 88.7 % | 0.0 % | 0.0 % | 0.0 % | - | 89.6 % | - | - |  |
| 2201 | x31_y3 | outer | 0.103 | 0.04 | 32,32 | 77.9 % | 56.5 % | 0.0 % | 4.2 % | 0.0 % | - | 89.7 % | - | - |  |
| 2202 | x33_y4 | outer | 0.094 | 0.03 | 20,28 | 83.3 % | 60.2 % | 0.0 % | 1.9 % | 0.0 % | - | 90.6 % | - | - |  |
| 2203 | x6_y3 | outer | 0.092 | -0.01 | -32,8 | 97.1 % | 85.7 % | 0.0 % | 0.0 % | 0.0 % | - | 90.8 % | - | - |  |
| 2204 | x9_y3 | outer | 0.068 | 0.07 | -4,20 | 95.3 % | 95.3 % | 0.0 % | 0.0 % | 0.0 % | - | 93.2 % | - | - |  |
| 2205 | x-49_y4 | outer | 0.064 | -0.02 | 32,-12 | 82.3 % | 78.2 % | 0.0 % | 11.9 % | 0.0 % | - | 93.6 % | - | - |  |
| 2206 | x-51_y4 | outer | 0.062 | 0.08 | -32,32 | 80.2 % | 75.5 % | 0.0 % | 11.9 % | 0.0 % | - | 93.8 % | - | - |  |
| 2207 | x-39_y3 | inner-ring | 0.061 | 0.11 | 24,32 | 75.7 % | 71.8 % | 0.0 % | 18.5 % | 0.0 % | - | 93.9 % | - | - |  |
| 2208 | x32_y4 | outer | 0.056 | 0.03 | -12,-12 | 88.4 % | 70.1 % | 0.0 % | 2.2 % | 0.0 % | - | 94.4 % | - | - |  |
| 2209 | x10_y3 | outer | 0.053 | 0.02 | 24,-20 | 95.8 % | 94.0 % | 0.0 % | 0.0 % | 0.0 % | - | 94.7 % | - | - |  |
| 2210 | x32_y3 | outer | 0.046 | 0.00 | 32,32 | 90.9 % | 68.8 % | 0.0 % | 2.4 % | 0.0 % | - | 95.4 % | - | - |  |
| 2211 | x5_y4 | outer | 0.040 | 0.01 | 32,28 | 99.6 % | 84.9 % | 0.0 % | 0.0 % | 0.0 % | - | 96.0 % | - | - |  |
| 2212 | x35_y4 | outer | 0.038 | 0.04 | 4,28 | 93.9 % | 70.2 % | 0.0 % | 1.0 % | 0.0 % | - | 96.2 % | - | - |  |
| 2213 | x36_y4 | outer | 0.031 | -0.01 | 8,20 | 92.9 % | 73.5 % | 0.0 % | 0.8 % | 0.0 % | - | 96.9 % | - | - |  |
| 2214 | x-5_y4 | outer | 0.028 | 0.01 | 8,-16 | 98.1 % | 95.2 % | 0.0 % | 0.0 % | 0.0 % | - | 97.2 % | - | - |  |
| 2215 | x34_y4 | outer | 0.028 | 0.05 | 16,16 | 93.4 % | 72.5 % | 0.0 % | 1.4 % | 0.0 % | - | 97.2 % | - | - |  |
| 2216 | x36_y3 | outer | 0.027 | 0.01 | -28,16 | 93.6 % | 71.8 % | 0.0 % | 1.7 % | 0.0 % | - | 97.3 % | - | - |  |
| 2217 | x34_y3 | outer | 0.024 | 0.04 | 16,-16 | 95.6 % | 72.3 % | 0.0 % | 0.8 % | 0.0 % | - | 97.6 % | - | - |  |
| 2218 | x22_y3 | outer | 0.023 | 0.09 | 32,-20 | 94.7 % | 80.7 % | 0.0 % | 1.5 % | 0.0 % | - | 97.7 % | - | - |  |
| 2219 | x17_y3 | outer | 0.022 | 0.03 | -32,8 | 99.0 % | 93.9 % | 0.0 % | 0.1 % | 0.0 % | - | 97.8 % | - | - |  |
| 2220 | x35_y3 | outer | 0.022 | 0.03 | -32,0 | 94.1 % | 72.8 % | 0.0 % | 1.9 % | 0.0 % | - | 97.8 % | - | - |  |
| 2221 | x37_y4 | outer | 0.020 | 0.03 | 16,0 | 96.0 % | 74.8 % | 0.0 % | 0.3 % | 0.0 % | - | 98.0 % | - | - |  |
| 2222 | x33_y3 | outer | 0.019 | 0.02 | 8,32 | 96.4 % | 74.7 % | 0.0 % | 0.8 % | 0.0 % | - | 98.1 % | - | - |  |
| 2223 | x37_y3 | outer | 0.018 | 0.03 | -20,-16 | 95.7 % | 75.4 % | 0.0 % | 1.0 % | 0.0 % | - | 98.2 % | - | - |  |
| 2224 | x31_y4 | outer | 0.017 | 0.02 | 32,32 | 97.2 % | 80.8 % | 0.0 % | 0.3 % | 0.0 % | - | 98.3 % | - | - |  |
| 2225 | x15_y3 | outer | 0.016 | 0.03 | 32,-32 | 98.7 % | 91.2 % | 0.0 % | 0.3 % | 0.0 % | - | 98.4 % | - | - |  |
| 2226 | x30_y4 | outer | 0.016 | 0.02 | -32,32 | 96.4 % | 83.1 % | 0.0 % | 0.9 % | 0.0 % | - | 98.4 % | - | - |  |
| 2227 | x29_y4 | outer | 0.014 | 0.07 | -32,-24 | 96.5 % | 81.4 % | 0.0 % | 1.4 % | 0.0 % | - | 98.6 % | - | - |  |
| 2228 | x38_y4 | outer | 0.014 | 0.02 | 28,-32 | 98.0 % | 76.8 % | 0.0 % | 0.1 % | 0.0 % | - | 98.6 % | - | - |  |
| 2229 | x19_y3 | outer | 0.013 | 0.06 | 20,-28 | 97.4 % | 87.0 % | 0.0 % | 1.4 % | 0.0 % | - | 98.7 % | - | - |  |
| 2230 | x39_y4 | outer | 0.013 | 0.01 | 8,-4 | 97.6 % | 79.8 % | 0.0 % | 0.6 % | 0.0 % | - | 98.7 % | - | - |  |
| 2231 | x38_y3 | outer | 0.012 | 0.04 | 28,-32 | 96.8 % | 78.2 % | 0.0 % | 1.7 % | 0.0 % | - | 98.8 % | - | - |  |
| 2232 | x16_y4 | outer | 0.011 | 0.04 | -32,-32 | 99.3 % | 94.7 % | 0.0 % | 0.1 % | 0.0 % | - | 98.9 % | - | - |  |
| 2233 | x12_y3 | outer | 0.010 | 0.00 | -32,-8 | 99.2 % | 93.8 % | 0.0 % | 0.0 % | 0.0 % | - | 99.0 % | - | - |  |
| 2234 | x4_y3 | outer | 0.010 | -0.01 | -12,-24 | 99.1 % | 95.5 % | 0.0 % | 0.4 % | 0.0 % | - | 99.0 % | - | - |  |
| 2235 | x40_y4 | outer | 0.009 | 0.06 | -32,-12 | 98.7 % | 83.2 % | 0.0 % | 0.1 % | 0.0 % | - | 99.1 % | - | - |  |
| 2236 | x41_y4 | outer | 0.009 | 0.04 | -8,32 | 99.6 % | 85.0 % | 0.0 % | 0.3 % | 0.0 % | - | 99.1 % | - | - |  |
| 2237 | x7_y3 | outer | 0.009 | 0.04 | -32,20 | 100.0 % | 91.9 % | 0.0 % | 0.0 % | 0.0 % | - | 99.1 % | - | - |  |
| 2238 | x-33_y3 | outer | 0.008 | 0.06 | 32,-24 | 96.8 % | 94.0 % | 0.0 % | 2.8 % | 0.0 % | - | 99.2 % | - | - |  |
| 2239 | x-10_y3 | sonhos-boca | 0.007 | 0.08 | 12,32 | 97.9 % | 96.5 % | 0.0 % | 0.8 % | 0.0 % | - | 99.3 % | - | - |  |
| 2240 | x14_y3 | outer | 0.007 | 0.05 | 24,-32 | 98.6 % | 92.5 % | 0.0 % | 0.6 % | 0.0 % | - | 99.3 % | - | - |  |
| 2241 | x14_y4 | outer | 0.007 | 0.02 | 32,-8 | 98.0 % | 92.8 % | 0.0 % | 1.7 % | 0.0 % | - | 99.3 % | - | - |  |
| 2242 | x-9_y3 | sonhos-boca | 0.006 | 0.07 | -32,8 | 96.6 % | 94.7 % | 0.0 % | 3.2 % | 0.0 % | - | 99.4 % | - | - |  |
| 2243 | x41_y3 | outer | 0.006 | 0.07 | -28,-32 | 98.9 % | 81.1 % | 0.0 % | 0.4 % | 0.0 % | - | 99.4 % | - | - |  |
| 2244 | x39_y3 | outer | 0.005 | 0.02 | -32,-12 | 98.7 % | 84.8 % | 0.0 % | 0.4 % | 0.0 % | - | 99.5 % | - | - |  |
| 2245 | x-7_y3 | outer | 0.004 | 0.02 | 32,32 | 99.4 % | 98.8 % | 0.0 % | 0.0 % | 0.0 % | - | 99.6 % | - | - |  |
| 2246 | x20_y3 | outer | 0.004 | -0.01 | 16,12 | 99.5 % | 90.3 % | 0.0 % | 0.1 % | 0.0 % | - | 99.6 % | - | - |  |
| 2247 | x40_y3 | outer | 0.004 | 0.08 | -16,-4 | 98.5 % | 83.3 % | 0.0 % | 0.3 % | 0.0 % | - | 99.6 % | - | - |  |
| 2248 | x-31_y3 | outer | 0.003 | 0.18 | 32,32 | 98.7 % | 97.2 % | 0.0 % | 0.6 % | 0.0 % | - | 99.7 % | - | - |  |
| 2249 | x26_y4 | outer | 0.003 | 0.04 | -8,0 | 99.4 % | 89.3 % | 0.0 % | 0.1 % | 0.0 % | - | 99.7 % | - | - |  |
| 2250 | x27_y4 | outer | 0.003 | -0.01 | 16,32 | 99.3 % | 88.9 % | 0.0 % | 0.4 % | 0.0 % | - | 99.7 % | - | - |  |
| 2251 | x28_y4 | outer | 0.003 | 0.01 | 16,-16 | 99.1 % | 85.9 % | 0.0 % | 0.4 % | 0.0 % | - | 99.7 % | - | - |  |
| 2252 | x-48_y4 | outer | 0.002 | 0.02 | 12,32 | 98.9 % | 95.9 % | 0.0 % | 1.3 % | 0.0 % | - | 99.8 % | - | - |  |
| 2253 | x11_y4 | outer | 0.002 | -0.02 | -28,32 | 99.7 % | 93.5 % | 0.0 % | 0.5 % | 0.0 % | - | 99.8 % | - | - |  |
| 2254 | x21_y3 | outer | 0.002 | 0.04 | -32,-32 | 98.7 % | 86.6 % | 0.0 % | 1.0 % | 0.0 % | - | 99.8 % | - | - |  |
| 2255 | x-12_y3 | inner-ring | 0.001 | 0.06 | -16,16 | 99.4 % | 98.5 % | 0.0 % | 0.4 % | 0.0 % | - | 99.9 % | - | - |  |
| 2256 | x-16_y3 | outer | 0.001 | -0.03 | 24,8 | 99.1 % | 98.7 % | 0.0 % | 0.6 % | 0.0 % | - | 99.9 % | - | - |  |
| 2257 | x-6_y4 | outer | 0.001 | 0.03 | -16,-32 | 100.0 % | 99.4 % | 0.0 % | 0.0 % | 0.0 % | - | 99.9 % | - | - |  |
| 2258 | x15_y4 | outer | 0.001 | 0.03 | -32,-32 | 99.6 % | 96.2 % | 0.0 % | 0.4 % | 0.0 % | - | 99.9 % | - | - |  |
| 2259 | x18_y3 | outer | 0.001 | -0.03 | 32,32 | 99.7 % | 92.6 % | 0.0 % | 0.4 % | 0.0 % | - | 99.9 % | - | - |  |
| 2260 | x23_y4 | outer | 0.001 | 0.09 | 28,32 | 99.9 % | 92.5 % | 0.0 % | 0.1 % | 0.0 % | - | 99.9 % | - | - |  |
| 2261 | x25_y4 | outer | 0.001 | 0.05 | -32,-24 | 100.0 % | 92.6 % | 0.0 % | 0.0 % | 0.0 % | - | 99.9 % | - | - |  |
| 2262 | x-10_y4 | outer | 0.000 | 0.05 | -32,-28 | 100.0 % | 99.8 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2263 | x-11_y4 | outer | 0.000 | 0.01 | 32,-28 | 100.0 % | 99.9 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2264 | x-12_y4 | outer | 0.000 | 0.04 | 24,-32 | 100.0 % | 100.0 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2265 | x-13_y3 | inner-ring | 0.000 | 0.10 | -32,32 | 99.7 % | 99.4 % | 0.0 % | 0.3 % | 0.0 % | - | 100.0 % | - | - |  |
| 2266 | x-13_y4 | outer | 0.000 | 0.04 | -8,-32 | 100.0 % | 100.0 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2267 | x-14_y3 | inner-ring | 0.000 | 0.04 | 8,16 | 100.0 % | 99.9 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2268 | x-14_y4 | outer | 0.000 | 0.04 | 12,32 | 100.0 % | 100.0 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2269 | x-15_y3 | outer | 0.000 | 0.02 | 16,-20 | 100.0 % | 100.0 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2270 | x-15_y4 | outer | 0.000 | 0.03 | 20,-32 | 100.0 % | 99.9 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2271 | x-16_y4 | outer | 0.000 | 0.04 | -8,12 | 100.0 % | 100.0 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2272 | x-17_y3 | outer | 0.000 | 0.00 | 28,-32 | 99.7 % | 99.7 % | 0.0 % | 0.3 % | 0.0 % | - | 100.0 % | - | - |  |
| 2273 | x-17_y4 | outer | 0.000 | 0.04 | -24,32 | 100.0 % | 100.0 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2274 | x-18_y3 | outer | 0.000 | 0.01 | 24,28 | 100.0 % | 100.0 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2275 | x-18_y4 | outer | 0.000 | 0.00 | 32,28 | 100.0 % | 100.0 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2276 | x-19_y3 | outer | 0.000 | 0.08 | 24,32 | 100.0 % | 99.8 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2277 | x-19_y4 | outer | 0.000 | 0.08 | -32,0 | 100.0 % | 100.0 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2278 | x-20_y3 | outer | 0.000 | 0.02 | -16,32 | 100.0 % | 100.0 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2279 | x-20_y4 | outer | 0.000 | 0.01 | 32,12 | 100.0 % | 100.0 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2280 | x-21_y3 | outer | 0.000 | 0.01 | -28,-8 | 100.0 % | 100.0 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2281 | x-21_y4 | outer | 0.000 | 0.01 | 32,-32 | 100.0 % | 100.0 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2282 | x-22_y3 | outer | 0.000 | 0.02 | 8,24 | 100.0 % | 100.0 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2283 | x-22_y4 | outer | 0.000 | 0.05 | 8,28 | 100.0 % | 100.0 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2284 | x-23_y3 | outer | 0.000 | 0.07 | -28,-32 | 100.0 % | 100.0 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2285 | x-23_y4 | outer | 0.000 | -0.01 | 32,-20 | 100.0 % | 100.0 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2286 | x-24_y3 | outer | 0.000 | 0.05 | -32,-32 | 100.0 % | 100.0 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2287 | x-24_y4 | outer | 0.000 | 0.03 | 28,16 | 100.0 % | 100.0 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2288 | x-25_y3 | outer | 0.000 | 0.02 | 32,32 | 100.0 % | 100.0 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2289 | x-25_y4 | outer | 0.000 | 0.06 | 20,8 | 100.0 % | 100.0 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2290 | x-26_y3 | outer | 0.000 | 0.02 | 20,32 | 100.0 % | 100.0 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2291 | x-26_y4 | outer | 0.000 | 0.04 | 32,-32 | 100.0 % | 100.0 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2292 | x-27_y3 | outer | 0.000 | 0.01 | -28,-16 | 100.0 % | 100.0 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2293 | x-27_y4 | outer | 0.000 | 0.03 | -8,-32 | 100.0 % | 100.0 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2294 | x-28_y3 | outer | 0.000 | 0.03 | -12,24 | 100.0 % | 100.0 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2295 | x-28_y4 | outer | 0.000 | 0.09 | -8,-32 | 100.0 % | 99.9 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2296 | x-29_y3 | outer | 0.000 | 0.02 | 24,-24 | 100.0 % | 100.0 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2297 | x-29_y4 | outer | 0.000 | 0.05 | 8,-28 | 100.0 % | 100.0 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2298 | x-30_y3 | outer | 0.000 | 0.05 | 32,-24 | 99.4 % | 99.1 % | 0.0 % | 0.4 % | 0.0 % | - | 100.0 % | - | - |  |
| 2299 | x-30_y4 | outer | 0.000 | 0.01 | -4,-24 | 100.0 % | 100.0 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2300 | x-31_y4 | outer | 0.000 | 0.01 | -32,24 | 100.0 % | 100.0 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2301 | x-32_y3 | outer | 0.000 | 0.00 | 32,20 | 100.0 % | 98.5 % | 0.0 % | 0.3 % | 0.0 % | - | 100.0 % | - | - |  |
| 2302 | x-32_y4 | outer | 0.000 | 0.03 | -8,0 | 100.0 % | 100.0 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2303 | x-33_y4 | outer | 0.000 | 0.03 | 28,32 | 100.0 % | 100.0 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2304 | x-34_y4 | outer | 0.000 | 0.05 | -4,-8 | 100.0 % | 100.0 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2305 | x-35_y4 | outer | 0.000 | 0.01 | 16,32 | 100.0 % | 100.0 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2306 | x-36_y4 | outer | 0.000 | 0.01 | -16,-16 | 100.0 % | 100.0 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2307 | x-37_y4 | outer | 0.000 | -0.00 | 12,24 | 100.0 % | 100.0 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2308 | x-38_y4 | outer | 0.000 | -0.01 | -8,-24 | 100.0 % | 100.0 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2309 | x-39_y4 | outer | 0.000 | 0.03 | -32,-8 | 100.0 % | 100.0 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2310 | x-40_y4 | outer | 0.000 | 0.06 | 32,24 | 100.0 % | 100.0 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2311 | x-41_y4 | outer | 0.000 | 0.04 | 16,-8 | 100.0 % | 100.0 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2312 | x-42_y4 | outer | 0.000 | 0.06 | -28,-16 | 100.0 % | 100.0 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2313 | x-43_y4 | outer | 0.000 | 0.02 | 28,-32 | 100.0 % | 100.0 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2314 | x-44_y4 | outer | 0.000 | 0.02 | -32,0 | 100.0 % | 100.0 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2315 | x-45_y4 | outer | 0.000 | 0.05 | -4,-12 | 100.0 % | 99.5 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2316 | x-46_y4 | outer | 0.000 | 0.05 | 8,-4 | 100.0 % | 99.6 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2317 | x-47_y4 | outer | 0.000 | 0.07 | 8,-16 | 100.0 % | 99.4 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2318 | x-7_y4 | outer | 0.000 | 0.03 | -32,-8 | 100.0 % | 99.8 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2319 | x-8_y3 | sonhos-boca | 0.000 | -0.01 | -32,32 | 99.6 % | 99.0 % | 0.0 % | 0.5 % | 0.0 % | - | 100.0 % | - | - |  |
| 2320 | x-8_y4 | outer | 0.000 | 0.03 | -32,0 | 100.0 % | 99.6 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2321 | x-9_y4 | outer | 0.000 | 0.05 | 28,-8 | 100.0 % | 99.5 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2322 | x11_y3 | outer | 0.000 | 0.06 | 0,-32 | 99.7 % | 96.6 % | 0.0 % | 0.1 % | 0.0 % | - | 100.0 % | - | - |  |
| 2323 | x16_y3 | outer | 0.000 | 0.03 | -28,20 | 99.6 % | 94.0 % | 0.0 % | 0.3 % | 0.0 % | - | 100.0 % | - | - |  |
| 2324 | x18_y4 | outer | 0.000 | 0.06 | -32,-24 | 100.0 % | 95.6 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |
| 2325 | x19_y4 | outer | 0.000 | 0.04 | 28,24 | 100.0 % | 96.2 % | 0.0 % | 0.1 % | 0.0 % | - | 100.0 % | - | - |  |
| 2326 | x20_y4 | outer | 0.000 | 0.01 | 20,-24 | 99.7 % | 94.0 % | 0.0 % | 0.1 % | 0.0 % | - | 100.0 % | - | - |  |
| 2327 | x21_y4 | outer | 0.000 | 0.05 | 32,32 | 99.9 % | 94.7 % | 0.0 % | 0.1 % | 0.0 % | - | 100.0 % | - | - |  |
| 2328 | x22_y4 | outer | 0.000 | 0.07 | 28,20 | 99.9 % | 93.4 % | 0.0 % | 0.3 % | 0.0 % | - | 100.0 % | - | - |  |
| 2329 | x24_y4 | outer | 0.000 | 0.02 | 16,-32 | 99.9 % | 93.3 % | 0.0 % | 0.3 % | 0.0 % | - | 100.0 % | - | - |  |
| 2330 | x8_y3 | outer | 0.000 | 0.01 | -32,-28 | 100.0 % | 97.7 % | 0.0 % | 0.0 % | 0.0 % | - | 100.0 % | - | - |  |

## Crops of suspect cells

### x33_y1 (water_invented, classes, missing)

![x33_y1](photo-audit/x33_y1.jpg)

### x34_y1 (water_invented, missing)

![x34_y1](photo-audit/x34_y1.jpg)

### x31_y1 (water_invented, missing)

![x31_y1](photo-audit/x31_y1.jpg)

### x32_y1 (water_invented, missing)

![x32_y1](photo-audit/x32_y1.jpg)

### x30_y1 (water_invented, missing)

![x30_y1](photo-audit/x30_y1.jpg)

### x29_y1 (missing, roads)

![x29_y1](photo-audit/x29_y1.jpg)

### x-58_y2 (water_invented, classes)

![x-58_y2](photo-audit/x-58_y2.jpg)

### x-37_y2 (structure, orientation, shift, missing)

![x-37_y2](photo-audit/x-37_y2.jpg)

### x-36_y2 (structure, orientation, shift, missing)

![x-36_y2](photo-audit/x-36_y2.jpg)

### x-2_y-3 (orientation, shift, water_invented)

![x-2_y-3](photo-audit/x-2_y-3.jpg)

### x28_y1 (missing)

![x28_y1](photo-audit/x28_y1.jpg)

### x17_y-13 (structure, orientation, classes, missing)

![x17_y-13](photo-audit/x17_y-13.jpg)

### x0_y-16 (water_invented)

![x0_y-16](photo-audit/x0_y-16.jpg)

### x-3_y-6 (water_invented)

![x-3_y-6](photo-audit/x-3_y-6.jpg)

### x27_y1 (missing)

![x27_y1](photo-audit/x27_y1.jpg)

### x-63_y2 (classes, roads)

![x-63_y2](photo-audit/x-63_y2.jpg)

### x-59_y1 (classes, roads)

![x-59_y1](photo-audit/x-59_y1.jpg)

### x18_y-13 (structure, orientation, shift, classes, missing)

![x18_y-13](photo-audit/x18_y-13.jpg)

### x24_y1 (missing)

![x24_y1](photo-audit/x24_y1.jpg)

### x26_y1 (missing)

![x26_y1](photo-audit/x26_y1.jpg)

### x25_y1 (missing)

![x25_y1](photo-audit/x25_y1.jpg)

### x18_y-14 (structure, orientation, classes, missing)

![x18_y-14](photo-audit/x18_y-14.jpg)

### x-62_y2 (roads)

![x-62_y2](photo-audit/x-62_y2.jpg)

### x-58_y3 (classes, roads)

![x-58_y3](photo-audit/x-58_y3.jpg)

### x19_y-11 (structure, orientation, roads)

![x19_y-11](photo-audit/x19_y-11.jpg)

### x-1_y-9 (orientation)

![x-1_y-9](photo-audit/x-1_y-9.jpg)

### x20_y-5 (roads)

![x20_y-5](photo-audit/x20_y-5.jpg)

### x-55_y-11 (structure, orientation, classes, missing)

![x-55_y-11](photo-audit/x-55_y-11.jpg)

### x-64_y-15 (structure, orientation, classes)

![x-64_y-15](photo-audit/x-64_y-15.jpg)

### x-52_y3 (missing)

![x-52_y3](photo-audit/x-52_y3.jpg)

### x3_y-4 (classes)

![x3_y-4](photo-audit/x3_y-4.jpg)

### x-2_y-9 (orientation)

![x-2_y-9](photo-audit/x-2_y-9.jpg)

### x3_y-12 (orientation)

![x3_y-12](photo-audit/x3_y-12.jpg)

### x-64_y1 (classes)

![x-64_y1](photo-audit/x-64_y1.jpg)

### x17_y-15 (structure, orientation, classes)

![x17_y-15](photo-audit/x17_y-15.jpg)

### x21_y1 (missing)

![x21_y1](photo-audit/x21_y1.jpg)

### x-47_y-16 (classes, missing, roads)

![x-47_y-16](photo-audit/x-47_y-16.jpg)

### x-64_y-4 (structure, orientation)

![x-64_y-4](photo-audit/x-64_y-4.jpg)

### x17_y1 (missing)

![x17_y1](photo-audit/x17_y1.jpg)

### x28_y-6 (orientation)

![x28_y-6](photo-audit/x28_y-6.jpg)

### x22_y-8 (orientation)

![x22_y-8](photo-audit/x22_y-8.jpg)

### x-63_y-6 (classes, roads)

![x-63_y-6](photo-audit/x-63_y-6.jpg)

### x-40_y-16 (structure, orientation)

![x-40_y-16](photo-audit/x-40_y-16.jpg)

### x-63_y1 (classes, roads)

![x-63_y1](photo-audit/x-63_y1.jpg)

### x-48_y1 (roads)

![x-48_y1](photo-audit/x-48_y1.jpg)

### x-63_y-14 (structure, orientation, classes)

![x-63_y-14](photo-audit/x-63_y-14.jpg)

### x-53_y-13 (structure, orientation, classes)

![x-53_y-13](photo-audit/x-53_y-13.jpg)

### x-60_y-1 (classes, roads)

![x-60_y-1](photo-audit/x-60_y-1.jpg)

### x-38_y2 (missing)

![x-38_y2](photo-audit/x-38_y2.jpg)

### x-64_y-1 (classes, roads)

![x-64_y-1](photo-audit/x-64_y-1.jpg)

### x8_y-11 (structure, orientation)

![x8_y-11](photo-audit/x8_y-11.jpg)

### x20_y-15 (classes, missing)

![x20_y-15](photo-audit/x20_y-15.jpg)

### x19_y1 (missing)

![x19_y1](photo-audit/x19_y1.jpg)

### x21_y-13 (roads)

![x21_y-13](photo-audit/x21_y-13.jpg)

### x-35_y-4 (structure, roads)

![x-35_y-4](photo-audit/x-35_y-4.jpg)

### x21_y-14 (roads)

![x21_y-14](photo-audit/x21_y-14.jpg)

### x-54_y-14 (structure, orientation, classes, missing)

![x-54_y-14](photo-audit/x-54_y-14.jpg)

### x20_y1 (missing)

![x20_y1](photo-audit/x20_y1.jpg)

### x-5_y-10 (structure, orientation)

![x-5_y-10](photo-audit/x-5_y-10.jpg)

### x-7_y0 (roads)

![x-7_y0](photo-audit/x-7_y0.jpg)

### x-7_y-7 (structure, orientation, shift)

![x-7_y-7](photo-audit/x-7_y-7.jpg)

### x-59_y-1 (classes)

![x-59_y-1](photo-audit/x-59_y-1.jpg)

### x41_y-14 (structure, classes)

![x41_y-14](photo-audit/x41_y-14.jpg)

### x-58_y-13 (classes, roads)

![x-58_y-13](photo-audit/x-58_y-13.jpg)

### x23_y-14 (structure, orientation)

![x23_y-14](photo-audit/x23_y-14.jpg)

### x14_y1 (missing)

![x14_y1](photo-audit/x14_y1.jpg)

### x-63_y-15 (structure, orientation, classes)

![x-63_y-15](photo-audit/x-63_y-15.jpg)

### x-55_y-10 (structure, orientation, classes)

![x-55_y-10](photo-audit/x-55_y-10.jpg)

### x-55_y-14 (classes, missing)

![x-55_y-14](photo-audit/x-55_y-14.jpg)

### x-61_y-17 (orientation, classes)

![x-61_y-17](photo-audit/x-61_y-17.jpg)

### x23_y-7 (classes)

![x23_y-7](photo-audit/x23_y-7.jpg)

### x-61_y1 (classes, roads)

![x-61_y1](photo-audit/x-61_y1.jpg)

### x-50_y-13 (classes, missing)

![x-50_y-13](photo-audit/x-50_y-13.jpg)

### x-3_y-13 (structure, orientation, roads)

![x-3_y-13](photo-audit/x-3_y-13.jpg)

### x4_y-12 (orientation)

![x4_y-12](photo-audit/x4_y-12.jpg)

### x22_y-10 (structure, orientation)

![x22_y-10](photo-audit/x22_y-10.jpg)

### x-1_y-7 (orientation, roofs_no_road)

![x-1_y-7](photo-audit/x-1_y-7.jpg)

### x-61_y-1 (classes, roads)

![x-61_y-1](photo-audit/x-61_y-1.jpg)

### x-1_y-4 (structure, orientation)

![x-1_y-4](photo-audit/x-1_y-4.jpg)

### x20_y-8 (roads)

![x20_y-8](photo-audit/x20_y-8.jpg)

### x-56_y-8 (classes, roads)

![x-56_y-8](photo-audit/x-56_y-8.jpg)

### x-47_y-13 (structure, orientation)

![x-47_y-13](photo-audit/x-47_y-13.jpg)

### x-59_y-11 (classes, roads)

![x-59_y-11](photo-audit/x-59_y-11.jpg)

### x-64_y0 (classes)

![x-64_y0](photo-audit/x-64_y0.jpg)

### x-41_y-17 (orientation)

![x-41_y-17](photo-audit/x-41_y-17.jpg)

### x41_y-13 (orientation, classes)

![x41_y-13](photo-audit/x41_y-13.jpg)

### x18_y-11 (roads)

![x18_y-11](photo-audit/x18_y-11.jpg)

### x-62_y-13 (structure, orientation, classes)

![x-62_y-13](photo-audit/x-62_y-13.jpg)

### x-50_y-12 (classes)

![x-50_y-12](photo-audit/x-50_y-12.jpg)

### x-63_y0 (roads)

![x-63_y0](photo-audit/x-63_y0.jpg)

### x-60_y0 (classes, roads)

![x-60_y0](photo-audit/x-60_y0.jpg)

### x-3_y-11 (structure, orientation)

![x-3_y-11](photo-audit/x-3_y-11.jpg)

### x11_y-4 (roads)

![x11_y-4](photo-audit/x11_y-4.jpg)

### x19_y-14 (classes)

![x19_y-14](photo-audit/x19_y-14.jpg)

### x-48_y-12 (structure, classes)

![x-48_y-12](photo-audit/x-48_y-12.jpg)

### x-51_y-11 (structure, classes)

![x-51_y-11](photo-audit/x-51_y-11.jpg)

### x33_y-6 (structure)

![x33_y-6](photo-audit/x33_y-6.jpg)

### x19_y-15 (classes, missing)

![x19_y-15](photo-audit/x19_y-15.jpg)

### x-63_y-8 (classes, roads)

![x-63_y-8](photo-audit/x-63_y-8.jpg)

### x-64_y-17 (classes)

![x-64_y-17](photo-audit/x-64_y-17.jpg)

### x34_y-13 (structure, orientation)

![x34_y-13](photo-audit/x34_y-13.jpg)

### x18_y-15 (classes)

![x18_y-15](photo-audit/x18_y-15.jpg)

### x-22_y-9 (structure, orientation)

![x-22_y-9](photo-audit/x-22_y-9.jpg)

### x40_y-13 (classes)

![x40_y-13](photo-audit/x40_y-13.jpg)

### x16_y-13 (classes, missing)

![x16_y-13](photo-audit/x16_y-13.jpg)

### x9_y-13 (roads)

![x9_y-13](photo-audit/x9_y-13.jpg)

### x-50_y-10 (structure, classes)

![x-50_y-10](photo-audit/x-50_y-10.jpg)

### x-39_y-10 (structure, orientation)

![x-39_y-10](photo-audit/x-39_y-10.jpg)

### x-42_y-17 (structure, orientation)

![x-42_y-17](photo-audit/x-42_y-17.jpg)

### x-59_y0 (classes)

![x-59_y0](photo-audit/x-59_y0.jpg)

### x-62_y0 (classes, roads)

![x-62_y0](photo-audit/x-62_y0.jpg)

### x-62_y1 (classes, roads)

![x-62_y1](photo-audit/x-62_y1.jpg)

### x5_y-12 (orientation, classes)

![x5_y-12](photo-audit/x5_y-12.jpg)

### x-39_y-17 (structure, orientation)

![x-39_y-17](photo-audit/x-39_y-17.jpg)

### x-53_y-9 (structure, orientation, classes)

![x-53_y-9](photo-audit/x-53_y-9.jpg)

### x-51_y-13 (classes, missing)

![x-51_y-13](photo-audit/x-51_y-13.jpg)

### x-37_y-12 (structure, orientation)

![x-37_y-12](photo-audit/x-37_y-12.jpg)

### x21_y-16 (classes, missing)

![x21_y-16](photo-audit/x21_y-16.jpg)

### x21_y-15 (missing)

![x21_y-15](photo-audit/x21_y-15.jpg)

### x39_y-17 (roads)

![x39_y-17](photo-audit/x39_y-17.jpg)

### x-59_y-12 (classes, roads)

![x-59_y-12](photo-audit/x-59_y-12.jpg)

### x-38_y-14 (structure, orientation)

![x-38_y-14](photo-audit/x-38_y-14.jpg)

### x-46_y-16 (classes)

![x-46_y-16](photo-audit/x-46_y-16.jpg)

### x-61_y-6 (classes)

![x-61_y-6](photo-audit/x-61_y-6.jpg)

### x-3_y-12 (structure, orientation)

![x-3_y-12](photo-audit/x-3_y-12.jpg)

### x-60_y-2 (classes, roads)

![x-60_y-2](photo-audit/x-60_y-2.jpg)

### x-37_y-9 (structure, orientation)

![x-37_y-9](photo-audit/x-37_y-9.jpg)

### x40_y-12 (classes)

![x40_y-12](photo-audit/x40_y-12.jpg)

### x-43_y-15 (structure, orientation)

![x-43_y-15](photo-audit/x-43_y-15.jpg)

### x-35_y-13 (structure, orientation)

![x-35_y-13](photo-audit/x-35_y-13.jpg)

### x0_y-7 (orientation, roofs_no_road)

![x0_y-7](photo-audit/x0_y-7.jpg)

### x-64_y-3 (roads)

![x-64_y-3](photo-audit/x-64_y-3.jpg)

### x34_y-5 (classes)

![x34_y-5](photo-audit/x34_y-5.jpg)

### x-58_y-11 (classes, roads)

![x-58_y-11](photo-audit/x-58_y-11.jpg)

### x-40_y-15 (structure, orientation)

![x-40_y-15](photo-audit/x-40_y-15.jpg)

### x-64_y-14 (classes)

![x-64_y-14](photo-audit/x-64_y-14.jpg)

### x23_y-2 (structure, orientation)

![x23_y-2](photo-audit/x23_y-2.jpg)

### x-60_y-5 (classes, roads)

![x-60_y-5](photo-audit/x-60_y-5.jpg)

### x-62_y-8 (classes, roads)

![x-62_y-8](photo-audit/x-62_y-8.jpg)

### x-41_y-12 (structure, orientation)

![x-41_y-12](photo-audit/x-41_y-12.jpg)

### x-63_y-10 (classes, roads)

![x-63_y-10](photo-audit/x-63_y-10.jpg)

### x-56_y-6 (classes, roads)

![x-56_y-6](photo-audit/x-56_y-6.jpg)

### x-56_y-14 (classes)

![x-56_y-14](photo-audit/x-56_y-14.jpg)

### x-52_y-13 (classes)

![x-52_y-13](photo-audit/x-52_y-13.jpg)

### x25_y-16 (classes, roads)

![x25_y-16](photo-audit/x25_y-16.jpg)

### x-60_y-12 (classes, roads)

![x-60_y-12](photo-audit/x-60_y-12.jpg)

### x-31_y-10 (structure, orientation)

![x-31_y-10](photo-audit/x-31_y-10.jpg)

### x-28_y-8 (structure, orientation)

![x-28_y-8](photo-audit/x-28_y-8.jpg)

### x24_y-7 (classes)

![x24_y-7](photo-audit/x24_y-7.jpg)

### x36_y-15 (structure, orientation)

![x36_y-15](photo-audit/x36_y-15.jpg)

### x-46_y-11 (structure, orientation)

![x-46_y-11](photo-audit/x-46_y-11.jpg)

### x-43_y-14 (structure, orientation)

![x-43_y-14](photo-audit/x-43_y-14.jpg)

### x-37_y-13 (structure, orientation)

![x-37_y-13](photo-audit/x-37_y-13.jpg)

### x-61_y0 (classes, roads)

![x-61_y0](photo-audit/x-61_y0.jpg)

### x-50_y-7 (structure, orientation)

![x-50_y-7](photo-audit/x-50_y-7.jpg)

### x-62_y-2 (classes, roads)

![x-62_y-2](photo-audit/x-62_y-2.jpg)

### x-1_y-16 (roads)

![x-1_y-16](photo-audit/x-1_y-16.jpg)

### x-63_y-17 (classes)

![x-63_y-17](photo-audit/x-63_y-17.jpg)

### x-62_y-6 (classes, roads)

![x-62_y-6](photo-audit/x-62_y-6.jpg)

### x-47_y-17 (classes, roads)

![x-47_y-17](photo-audit/x-47_y-17.jpg)

### x-62_y-10 (classes, roads)

![x-62_y-10](photo-audit/x-62_y-10.jpg)

### x-64_y-10 (classes, roads)

![x-64_y-10](photo-audit/x-64_y-10.jpg)

### x-49_y-17 (classes, roads)

![x-49_y-17](photo-audit/x-49_y-17.jpg)

### x-60_y-11 (classes)

![x-60_y-11](photo-audit/x-60_y-11.jpg)

### x-27_y-11 (structure, orientation)

![x-27_y-11](photo-audit/x-27_y-11.jpg)

### x-30_y-9 (structure, orientation)

![x-30_y-9](photo-audit/x-30_y-9.jpg)

### x-60_y-10 (classes)

![x-60_y-10](photo-audit/x-60_y-10.jpg)

### x20_y-9 (structure)

![x20_y-9](photo-audit/x20_y-9.jpg)

### x-3_y-17 (roads)

![x-3_y-17](photo-audit/x-3_y-17.jpg)

### x-27_y-14 (structure, orientation)

![x-27_y-14](photo-audit/x-27_y-14.jpg)

### x-6_y-9 (structure, orientation)

![x-6_y-9](photo-audit/x-6_y-9.jpg)

### x-48_y-16 (classes, roads)

![x-48_y-16](photo-audit/x-48_y-16.jpg)

### x37_y-5 (classes, roads)

![x37_y-5](photo-audit/x37_y-5.jpg)

### x-27_y-13 (structure, orientation)

![x-27_y-13](photo-audit/x-27_y-13.jpg)

### x-1_y-3 (structure, orientation, shift)

![x-1_y-3](photo-audit/x-1_y-3.jpg)

### x-61_y-2 (classes, roads)

![x-61_y-2](photo-audit/x-61_y-2.jpg)

### x-40_y-17 (classes)

![x-40_y-17](photo-audit/x-40_y-17.jpg)

### x-54_y-11 (classes, missing)

![x-54_y-11](photo-audit/x-54_y-11.jpg)

### x-20_y-12 (structure, orientation)

![x-20_y-12](photo-audit/x-20_y-12.jpg)

### x-64_y-8 (classes, roads)

![x-64_y-8](photo-audit/x-64_y-8.jpg)

### x-53_y-4 (roads)

![x-53_y-4](photo-audit/x-53_y-4.jpg)

### x17_y-9 (structure)

![x17_y-9](photo-audit/x17_y-9.jpg)

### x-58_y-9 (classes, roads)

![x-58_y-9](photo-audit/x-58_y-9.jpg)

### x-56_y-7 (classes, roads)

![x-56_y-7](photo-audit/x-56_y-7.jpg)

### x15_y-9 (structure, orientation)

![x15_y-9](photo-audit/x15_y-9.jpg)

### x-57_y-8 (classes, roads)

![x-57_y-8](photo-audit/x-57_y-8.jpg)

### x-23_y-10 (structure, orientation)

![x-23_y-10](photo-audit/x-23_y-10.jpg)

### x33_y-14 (structure)

![x33_y-14](photo-audit/x33_y-14.jpg)

### x-51_y-9 (classes)

![x-51_y-9](photo-audit/x-51_y-9.jpg)

### x-64_y-9 (classes, roads)

![x-64_y-9](photo-audit/x-64_y-9.jpg)

### x-39_y-13 (structure, orientation)

![x-39_y-13](photo-audit/x-39_y-13.jpg)

### x30_y-17 (structure)

![x30_y-17](photo-audit/x30_y-17.jpg)

### x19_y-12 (classes, roads)

![x19_y-12](photo-audit/x19_y-12.jpg)

### x-23_y-9 (structure, orientation)

![x-23_y-9](photo-audit/x-23_y-9.jpg)

### x-56_y-10 (classes)

![x-56_y-10](photo-audit/x-56_y-10.jpg)

### x41_y-7 (classes, roads)

![x41_y-7](photo-audit/x41_y-7.jpg)

### x-61_y-5 (classes, roads)

![x-61_y-5](photo-audit/x-61_y-5.jpg)

### x-56_y-16 (classes)

![x-56_y-16](photo-audit/x-56_y-16.jpg)

### x-59_y-6 (classes, roads)

![x-59_y-6](photo-audit/x-59_y-6.jpg)

### x-40_y-12 (structure, orientation)

![x-40_y-12](photo-audit/x-40_y-12.jpg)

### x-63_y-7 (classes, roads)

![x-63_y-7](photo-audit/x-63_y-7.jpg)

### x-26_y-14 (structure, orientation)

![x-26_y-14](photo-audit/x-26_y-14.jpg)

### x38_y-11 (classes)

![x38_y-11](photo-audit/x38_y-11.jpg)

### x30_y-7 (orientation)

![x30_y-7](photo-audit/x30_y-7.jpg)

### x-61_y-15 (classes, roads)

![x-61_y-15](photo-audit/x-61_y-15.jpg)

### x-62_y-1 (classes, roads)

![x-62_y-1](photo-audit/x-62_y-1.jpg)

### x18_y-10 (structure, orientation)

![x18_y-10](photo-audit/x18_y-10.jpg)

### x16_y-11 (classes, roads)

![x16_y-11](photo-audit/x16_y-11.jpg)

### x17_y-12 (classes, missing)

![x17_y-12](photo-audit/x17_y-12.jpg)

### x-62_y3 (classes, roads)

![x-62_y3](photo-audit/x-62_y3.jpg)

### x-60_y1 (classes, roads)

![x-60_y1](photo-audit/x-60_y1.jpg)

### x-26_y-15 (structure, orientation)

![x-26_y-15](photo-audit/x-26_y-15.jpg)

### x-63_y-1 (classes, roads)

![x-63_y-1](photo-audit/x-63_y-1.jpg)

### x32_y-11 (roads)

![x32_y-11](photo-audit/x32_y-11.jpg)

### x-64_y-11 (classes, roads)

![x-64_y-11](photo-audit/x-64_y-11.jpg)

### x39_y-14 (orientation, classes)

![x39_y-14](photo-audit/x39_y-14.jpg)

### x-57_y-9 (classes, roads)

![x-57_y-9](photo-audit/x-57_y-9.jpg)

### x-63_y-11 (classes, roads)

![x-63_y-11](photo-audit/x-63_y-11.jpg)

### x-63_y-3 (classes)

![x-63_y-3](photo-audit/x-63_y-3.jpg)

### x40_y-14 (classes)

![x40_y-14](photo-audit/x40_y-14.jpg)

### x-22_y-10 (orientation)

![x-22_y-10](photo-audit/x-22_y-10.jpg)

### x-48_y-5 (roads)

![x-48_y-5](photo-audit/x-48_y-5.jpg)

### x-63_y-5 (classes, roads)

![x-63_y-5](photo-audit/x-63_y-5.jpg)

### x-62_y-5 (classes, roads)

![x-62_y-5](photo-audit/x-62_y-5.jpg)

### x-63_y-4 (classes, roads)

![x-63_y-4](photo-audit/x-63_y-4.jpg)

### x-59_y-15 (classes)

![x-59_y-15](photo-audit/x-59_y-15.jpg)

### x-59_y-9 (classes, roads)

![x-59_y-9](photo-audit/x-59_y-9.jpg)

### x-63_y3 (classes, roads)

![x-63_y3](photo-audit/x-63_y3.jpg)

### x-62_y-3 (classes, roads)

![x-62_y-3](photo-audit/x-62_y-3.jpg)

### x-29_y-13 (structure, orientation)

![x-29_y-13](photo-audit/x-29_y-13.jpg)

### x12_y-14 (roads)

![x12_y-14](photo-audit/x12_y-14.jpg)

### x-41_y-16 (classes)

![x-41_y-16](photo-audit/x-41_y-16.jpg)

### x-58_y-10 (classes, roads)

![x-58_y-10](photo-audit/x-58_y-10.jpg)

### x-60_y-15 (classes, roads)

![x-60_y-15](photo-audit/x-60_y-15.jpg)

### x-48_y-17 (classes, roads)

![x-48_y-17](photo-audit/x-48_y-17.jpg)

### x-61_y3 (roads)

![x-61_y3](photo-audit/x-61_y3.jpg)

### x-40_y-10 (structure, orientation)

![x-40_y-10](photo-audit/x-40_y-10.jpg)

### x-60_y-13 (classes, roads)

![x-60_y-13](photo-audit/x-60_y-13.jpg)

### x-60_y-6 (classes, roads)

![x-60_y-6](photo-audit/x-60_y-6.jpg)

### x0_y-15 (roads)

![x0_y-15](photo-audit/x0_y-15.jpg)

### x-55_y-8 (classes, roads)

![x-55_y-8](photo-audit/x-55_y-8.jpg)

### x-64_y-7 (classes, roads)

![x-64_y-7](photo-audit/x-64_y-7.jpg)

### x9_y-15 (classes)

![x9_y-15](photo-audit/x9_y-15.jpg)

### x-60_y-16 (classes, roads)

![x-60_y-16](photo-audit/x-60_y-16.jpg)

### x14_y-8 (orientation)

![x14_y-8](photo-audit/x14_y-8.jpg)

### x-64_y-6 (classes, roads)

![x-64_y-6](photo-audit/x-64_y-6.jpg)

### x40_y-7 (classes)

![x40_y-7](photo-audit/x40_y-7.jpg)

### x-61_y-16 (classes, roads)

![x-61_y-16](photo-audit/x-61_y-16.jpg)

### x41_y-16 (roofs_no_road)

![x41_y-16](photo-audit/x41_y-16.jpg)

### x-46_y-15 (classes, roads)

![x-46_y-15](photo-audit/x-46_y-15.jpg)

### x-47_y-15 (classes, roads)

![x-47_y-15](photo-audit/x-47_y-15.jpg)

### x2_y-4 (classes)

![x2_y-4](photo-audit/x2_y-4.jpg)

### x-61_y-4 (classes, roads)

![x-61_y-4](photo-audit/x-61_y-4.jpg)

### x13_y-14 (roads)

![x13_y-14](photo-audit/x13_y-14.jpg)

### x-63_y-9 (classes, roads)

![x-63_y-9](photo-audit/x-63_y-9.jpg)

### x-59_y3 (classes)

![x-59_y3](photo-audit/x-59_y3.jpg)

### x-31_y-15 (structure)

![x-31_y-15](photo-audit/x-31_y-15.jpg)

### x-62_y-11 (classes, roads)

![x-62_y-11](photo-audit/x-62_y-11.jpg)

### x-45_y-9 (structure)

![x-45_y-9](photo-audit/x-45_y-9.jpg)

### x-60_y-14 (classes, roads)

![x-60_y-14](photo-audit/x-60_y-14.jpg)

### x-28_y-7 (structure, orientation)

![x-28_y-7](photo-audit/x-28_y-7.jpg)

### x16_y-16 (classes)

![x16_y-16](photo-audit/x16_y-16.jpg)

### x38_y-8 (classes)

![x38_y-8](photo-audit/x38_y-8.jpg)

### x-64_y2 (classes)

![x-64_y2](photo-audit/x-64_y2.jpg)

### x-37_y-17 (roads)

![x-37_y-17](photo-audit/x-37_y-17.jpg)

### x-28_y-11 (structure, orientation)

![x-28_y-11](photo-audit/x-28_y-11.jpg)

### x-62_y-4 (classes, roads)

![x-62_y-4](photo-audit/x-62_y-4.jpg)

### x-42_y-14 (structure)

![x-42_y-14](photo-audit/x-42_y-14.jpg)

### x25_y-17 (classes, roads)

![x25_y-17](photo-audit/x25_y-17.jpg)

### x-62_y-9 (classes, roads)

![x-62_y-9](photo-audit/x-62_y-9.jpg)

### x-58_y-8 (classes, roads)

![x-58_y-8](photo-audit/x-58_y-8.jpg)

### x-9_y-17 (roads)

![x-9_y-17](photo-audit/x-9_y-17.jpg)

### x-59_y-14 (classes, roads)

![x-59_y-14](photo-audit/x-59_y-14.jpg)

### x-57_y-11 (classes, roads)

![x-57_y-11](photo-audit/x-57_y-11.jpg)

### x-60_y-3 (roads)

![x-60_y-3](photo-audit/x-60_y-3.jpg)

### x-33_y-9 (structure)

![x-33_y-9](photo-audit/x-33_y-9.jpg)

### x-58_y-6 (classes)

![x-58_y-6](photo-audit/x-58_y-6.jpg)

### x-54_y-8 (classes, roads)

![x-54_y-8](photo-audit/x-54_y-8.jpg)

### x-62_y-7 (classes, roads)

![x-62_y-7](photo-audit/x-62_y-7.jpg)

### x-30_y-12 (orientation)

![x-30_y-12](photo-audit/x-30_y-12.jpg)

### x-8_y0 (roads)

![x-8_y0](photo-audit/x-8_y0.jpg)

### x-35_y-14 (orientation)

![x-35_y-14](photo-audit/x-35_y-14.jpg)

### x-8_y-17 (roads)

![x-8_y-17](photo-audit/x-8_y-17.jpg)

### x34_y-10 (classes, roads)

![x34_y-10](photo-audit/x34_y-10.jpg)

### x40_y-11 (classes)

![x40_y-11](photo-audit/x40_y-11.jpg)

### x-28_y-16 (roads)

![x-28_y-16](photo-audit/x-28_y-16.jpg)

### x-59_y-4 (roads)

![x-59_y-4](photo-audit/x-59_y-4.jpg)

### x-50_y-5 (classes)

![x-50_y-5](photo-audit/x-50_y-5.jpg)

### x-64_y-12 (classes, roads)

![x-64_y-12](photo-audit/x-64_y-12.jpg)

### x-59_y-13 (classes, roads)

![x-59_y-13](photo-audit/x-59_y-13.jpg)

### x-55_y-7 (classes)

![x-55_y-7](photo-audit/x-55_y-7.jpg)

### x22_y-16 (classes)

![x22_y-16](photo-audit/x22_y-16.jpg)

### x40_y-17 (roads)

![x40_y-17](photo-audit/x40_y-17.jpg)

### x13_y-10 (roads)

![x13_y-10](photo-audit/x13_y-10.jpg)

### x41_y-15 (classes)

![x41_y-15](photo-audit/x41_y-15.jpg)

### x-63_y-12 (classes, roads)

![x-63_y-12](photo-audit/x-63_y-12.jpg)

### x-61_y-10 (classes, roads)

![x-61_y-10](photo-audit/x-61_y-10.jpg)

### x-45_y-17 (classes)

![x-45_y-17](photo-audit/x-45_y-17.jpg)

### x-54_y-6 (classes)

![x-54_y-6](photo-audit/x-54_y-6.jpg)

### x-5_y-8 (classes)

![x-5_y-8](photo-audit/x-5_y-8.jpg)

### x-50_y-11 (classes)

![x-50_y-11](photo-audit/x-50_y-11.jpg)

### x-61_y-7 (classes, roads)

![x-61_y-7](photo-audit/x-61_y-7.jpg)

### x22_y-17 (classes)

![x22_y-17](photo-audit/x22_y-17.jpg)

### x39_y-15 (classes)

![x39_y-15](photo-audit/x39_y-15.jpg)

### x-61_y-8 (classes, roads)

![x-61_y-8](photo-audit/x-61_y-8.jpg)

### x-62_y-17 (classes, roads)

![x-62_y-17](photo-audit/x-62_y-17.jpg)

### x-60_y-7 (classes, roads)

![x-60_y-7](photo-audit/x-60_y-7.jpg)

### x-56_y-9 (classes)

![x-56_y-9](photo-audit/x-56_y-9.jpg)

### x13_y-15 (classes, roads)

![x13_y-15](photo-audit/x13_y-15.jpg)

### x19_y-4 (roads)

![x19_y-4](photo-audit/x19_y-4.jpg)

### x-60_y-4 (classes, roads)

![x-60_y-4](photo-audit/x-60_y-4.jpg)

### x-21_y-14 (roads)

![x-21_y-14](photo-audit/x-21_y-14.jpg)

### x-57_y-10 (classes, roads)

![x-57_y-10](photo-audit/x-57_y-10.jpg)

### x1_y-7 (classes)

![x1_y-7](photo-audit/x1_y-7.jpg)

### x-54_y-5 (roads)

![x-54_y-5](photo-audit/x-54_y-5.jpg)

### x-54_y-4 (roads)

![x-54_y-4](photo-audit/x-54_y-4.jpg)

### x-27_y-7 (structure)

![x-27_y-7](photo-audit/x-27_y-7.jpg)

### x18_y-12 (classes)

![x18_y-12](photo-audit/x18_y-12.jpg)

### x3_y-3 (classes)

![x3_y-3](photo-audit/x3_y-3.jpg)

### x-63_y-2 (classes)

![x-63_y-2](photo-audit/x-63_y-2.jpg)

### x-61_y-13 (classes)

![x-61_y-13](photo-audit/x-61_y-13.jpg)

### x15_y-10 (roads)

![x15_y-10](photo-audit/x15_y-10.jpg)

### x2_y-3 (classes)

![x2_y-3](photo-audit/x2_y-3.jpg)

### x-36_y-16 (roads)

![x-36_y-16](photo-audit/x-36_y-16.jpg)

### x5_y-9 (roads)

![x5_y-9](photo-audit/x5_y-9.jpg)

### x-55_y-5 (roads)

![x-55_y-5](photo-audit/x-55_y-5.jpg)

### x-3_y-16 (roads)

![x-3_y-16](photo-audit/x-3_y-16.jpg)

### x29_y-15 (classes, roads)

![x29_y-15](photo-audit/x29_y-15.jpg)

### x-51_y-15 (classes)

![x-51_y-15](photo-audit/x-51_y-15.jpg)

### x17_y-14 (classes)

![x17_y-14](photo-audit/x17_y-14.jpg)

### x-48_y-15 (classes)

![x-48_y-15](photo-audit/x-48_y-15.jpg)

### x22_y-13 (classes)

![x22_y-13](photo-audit/x22_y-13.jpg)

### x-46_y-13 (roads)

![x-46_y-13](photo-audit/x-46_y-13.jpg)

### x-60_y3 (classes)

![x-60_y3](photo-audit/x-60_y3.jpg)

### x22_y-15 (classes)

![x22_y-15](photo-audit/x22_y-15.jpg)

### x18_y-9 (roads)

![x18_y-9](photo-audit/x18_y-9.jpg)

### x-58_y-12 (classes, roads)

![x-58_y-12](photo-audit/x-58_y-12.jpg)

### x33_y-11 (roads)

![x33_y-11](photo-audit/x33_y-11.jpg)

### x5_y-7 (roads)

![x5_y-7](photo-audit/x5_y-7.jpg)

### x-56_y-17 (classes)

![x-56_y-17](photo-audit/x-56_y-17.jpg)

### x20_y-14 (classes)

![x20_y-14](photo-audit/x20_y-14.jpg)

### x10_y-15 (classes)

![x10_y-15](photo-audit/x10_y-15.jpg)

### x-61_y-9 (classes, roads)

![x-61_y-9](photo-audit/x-61_y-9.jpg)

### x15_y-15 (missing, roads)

![x15_y-15](photo-audit/x15_y-15.jpg)

### x37_y-9 (classes)

![x37_y-9](photo-audit/x37_y-9.jpg)

### x-53_y-7 (roads)

![x-53_y-7](photo-audit/x-53_y-7.jpg)

### x37_y-17 (classes)

![x37_y-17](photo-audit/x37_y-17.jpg)

### x-19_y-8 (roads)

![x-19_y-8](photo-audit/x-19_y-8.jpg)

### x-9_y-16 (roads)

![x-9_y-16](photo-audit/x-9_y-16.jpg)

### x-64_y-2 (classes)

![x-64_y-2](photo-audit/x-64_y-2.jpg)

### x-6_y0 (roads)

![x-6_y0](photo-audit/x-6_y0.jpg)

### x37_y-8 (classes)

![x37_y-8](photo-audit/x37_y-8.jpg)

### x-57_y-5 (classes)

![x-57_y-5](photo-audit/x-57_y-5.jpg)

### x-13_y-14 (roads)

![x-13_y-14](photo-audit/x-13_y-14.jpg)

### x16_y-12 (classes)

![x16_y-12](photo-audit/x16_y-12.jpg)

### x13_y-11 (roads)

![x13_y-11](photo-audit/x13_y-11.jpg)

### x16_y-14 (missing)

![x16_y-14](photo-audit/x16_y-14.jpg)

### x-48_y-13 (classes)

![x-48_y-13](photo-audit/x-48_y-13.jpg)

### x-55_y-12 (classes)

![x-55_y-12](photo-audit/x-55_y-12.jpg)

### x-33_y-13 (roads)

![x-33_y-13](photo-audit/x-33_y-13.jpg)

### x-10_y-16 (roads)

![x-10_y-16](photo-audit/x-10_y-16.jpg)

### x35_y-10 (classes, roads)

![x35_y-10](photo-audit/x35_y-10.jpg)

### x-32_y-17 (roads)

![x-32_y-17](photo-audit/x-32_y-17.jpg)

### x22_y-7 (roads)

![x22_y-7](photo-audit/x22_y-7.jpg)

### x-64_y-13 (classes)

![x-64_y-13](photo-audit/x-64_y-13.jpg)

### x23_y-17 (classes)

![x23_y-17](photo-audit/x23_y-17.jpg)

### x-34_y-11 (roads)

![x-34_y-11](photo-audit/x-34_y-11.jpg)

### x-49_y-13 (classes)

![x-49_y-13](photo-audit/x-49_y-13.jpg)

### x17_y-11 (roads)

![x17_y-11](photo-audit/x17_y-11.jpg)

### x10_y-13 (roads)

![x10_y-13](photo-audit/x10_y-13.jpg)

### x24_y-17 (classes)

![x24_y-17](photo-audit/x24_y-17.jpg)

### x40_y-6 (roofs_no_road)

![x40_y-6](photo-audit/x40_y-6.jpg)

### x13_y-16 (roads)

![x13_y-16](photo-audit/x13_y-16.jpg)

### x20_y-17 (classes)

![x20_y-17](photo-audit/x20_y-17.jpg)

### x-56_y-5 (roads)

![x-56_y-5](photo-audit/x-56_y-5.jpg)

### x-64_y-5 (classes)

![x-64_y-5](photo-audit/x-64_y-5.jpg)

### x-21_y-10 (roofs_no_road)

![x-21_y-10](photo-audit/x-21_y-10.jpg)

### x-57_y-6 (classes)

![x-57_y-6](photo-audit/x-57_y-6.jpg)

### x-6_y-10 (classes)

![x-6_y-10](photo-audit/x-6_y-10.jpg)

### x-4_y-13 (roads)

![x-4_y-13](photo-audit/x-4_y-13.jpg)

### x-43_y-1 (roads)

![x-43_y-1](photo-audit/x-43_y-1.jpg)

### x-51_y-2 (roads)

![x-51_y-2](photo-audit/x-51_y-2.jpg)

### x39_y-16 (classes)

![x39_y-16](photo-audit/x39_y-16.jpg)

### x-60_y-8 (classes, roads)

![x-60_y-8](photo-audit/x-60_y-8.jpg)

### x-62_y-12 (classes)

![x-62_y-12](photo-audit/x-62_y-12.jpg)

### x-51_y-16 (classes)

![x-51_y-16](photo-audit/x-51_y-16.jpg)

### x21_y-7 (roads)

![x21_y-7](photo-audit/x21_y-7.jpg)

### x-59_y-17 (classes)

![x-59_y-17](photo-audit/x-59_y-17.jpg)

### x37_y-10 (classes)

![x37_y-10](photo-audit/x37_y-10.jpg)

### x39_y-9 (classes)

![x39_y-9](photo-audit/x39_y-9.jpg)

## Runs

| Run | Audited | Failed | 3D roots | 2D tiles | Est. $ | Stop |
|---|---|---|---|---|---|---|
| [46210159025-1](https://github.com/jonathanperis/itaverso/actions/runs/46210159025) | 14 | 0 | 1 | 124 | 0.080 | - |
| [46211756077-1](https://github.com/jonathanperis/itaverso/actions/runs/46211756077) | 100 | 0 | 4 | 462 | 0.301 | - |
| [46217671190-1](https://github.com/jonathanperis/itaverso/actions/runs/46217671190) | 36 | 0 | 2 | 350 | 0.222 | - |
| [46267432295-1](https://github.com/jonathanperis/itaverso/actions/runs/46267432295) | 110 | 0 | 4 | 495 | 0.321 | - |
| [46273498420-1](https://github.com/jonathanperis/itaverso/actions/runs/46273498420) | 110 | 0 | 4 | 623 | 0.398 | - |
| [46277449635-1](https://github.com/jonathanperis/itaverso/actions/runs/46277449635) | 110 | 0 | 4 | 674 | 0.428 | - |
| [46280661153-1](https://github.com/jonathanperis/itaverso/actions/runs/46280661153) | 110 | 0 | 4 | 641 | 0.409 | - |
| [46280727834-1](https://github.com/jonathanperis/itaverso/actions/runs/46280727834) | 110 | 0 | 4 | 632 | 0.403 | - |
| [46280790727-1](https://github.com/jonathanperis/itaverso/actions/runs/46280790727) | 110 | 0 | 4 | 625 | 0.399 | - |
| [46288663071-1](https://github.com/jonathanperis/itaverso/actions/runs/46288663071) | 110 | 0 | 4 | 582 | 0.373 | - |
| [46288728268-1](https://github.com/jonathanperis/itaverso/actions/runs/46288728268) | 110 | 0 | 4 | 575 | 0.369 | - |
| [46288792548-1](https://github.com/jonathanperis/itaverso/actions/runs/46288792548) | 110 | 0 | 4 | 533 | 0.344 | - |
| [46288859663-1](https://github.com/jonathanperis/itaverso/actions/runs/46288859663) | 110 | 0 | 4 | 512 | 0.331 | - |
| [46716269640-1](https://github.com/jonathanperis/itaverso/actions/runs/46716269640) | 100 | 0 | 4 | 581 | 0.373 | - |
| [46729349499-1](https://github.com/jonathanperis/itaverso/actions/runs/46729349499) | 6 | 2 | 1 | 71 | 0.049 | Google refused 3 tile request(s) |
| [46729705534-1](https://github.com/jonathanperis/itaverso/actions/runs/46729705534) | 4 | 0 | 1 | 49 | 0.035 | - |
| [46735593296-1](https://github.com/jonathanperis/itaverso/actions/runs/46735593296) | 37 | 0 | 2 | 327 | 0.208 | - |
| [46750514062-1](https://github.com/jonathanperis/itaverso/actions/runs/46750514062) | 28 | 0 | 2 | 262 | 0.169 | - |
| [46783369103-1](https://github.com/jonathanperis/itaverso/actions/runs/46783369103) | 6 | 0 | 1 | 73 | 0.050 | - |
| [46784265338-1](https://github.com/jonathanperis/itaverso/actions/runs/46784265338) | 4 | 0 | 1 | 57 | 0.040 | - |
| [46784310739-1](https://github.com/jonathanperis/itaverso/actions/runs/46784310739) | 4 | 0 | 1 | 57 | 0.040 | - |
| [46787724547-1](https://github.com/jonathanperis/itaverso/actions/runs/46787724547) | 7 | 0 | 1 | 89 | 0.059 | - |
| [46817901430-1](https://github.com/jonathanperis/itaverso/actions/runs/46817901430) | 130 | 0 | 5 | 650 | 0.420 | - |
| [46817921971-1](https://github.com/jonathanperis/itaverso/actions/runs/46817921971) | 130 | 0 | 5 | 778 | 0.497 | - |
| [46865108344-1](https://github.com/jonathanperis/itaverso/actions/runs/46865108344) | 6 | 0 | 1 | 55 | 0.039 | - |
| [46929487033-1](https://github.com/jonathanperis/itaverso/actions/runs/46929487033) | 196 | 0 | 7 | 939 | 0.605 | Google request cap |
| [46929520442-1](https://github.com/jonathanperis/itaverso/actions/runs/46929520442) | 168 | 0 | 6 | 833 | 0.536 | Google request cap |
| [46940054768-1](https://github.com/jonathanperis/itaverso/actions/runs/46940054768) | 42 | 0 | 2 | 355 | 0.225 | Google request cap |
| [46940092861-1](https://github.com/jonathanperis/itaverso/actions/runs/46940092861) | 41 | 0 | 2 | 351 | 0.223 | Google request cap |
| [46951990956-1](https://github.com/jonathanperis/itaverso/actions/runs/46951990956) | 200 | 0 | 7 | 961 | 0.619 | - |
| [46952035660-1](https://github.com/jonathanperis/itaverso/actions/runs/46952035660) | 156 | 2 | 6 | 745 | 0.483 | Google refused 8 tile request(s) |
| [46952074797-1](https://github.com/jonathanperis/itaverso/actions/runs/46952074797) | 200 | 0 | 7 | 1021 | 0.655 | - |

Attribution: 3D base data: Google. Image model: xAI Grok Imagine. Compared with: 3D base data and 2D satellite: Google (transient, never stored). Roads and water: © OpenStreetMap contributors, ODbL 1.0.
