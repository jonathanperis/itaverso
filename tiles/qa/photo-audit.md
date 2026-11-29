# Photo audit: every cell against real imagery (#149)

Updated 2026-11-29T03:04:42.223Z. 137 cells scored, **45 suspect**. Reasons: structure 29, orientation 29, missing 1, water invented 1, roads 3, classes 11, shift 5.

Each stitched core is compared, inside the audit job only, with the Google 3D render of the same cell (same grid camera as generation) and with Google 2D satellite reprojected to our view at ground level; then with OpenStreetMap roads and water. The Google images are never stored or shown: this page has numbers, and crops of **our drawing and OSM only** (left the core; right the same with the OSM shoreline in cyan and OSM roads in yellow).

- **structure**: edge correlation with the render after the best shift (shift in px); **orientation**: agreement of edge directions;
- **land/water**: share of 8 m blocks where the drawing and the render agree on water vs land; **classes**: agreement of vegetation, built-up, sand and water shares;
- **invented**: built-up structure drawn where the photo is forest, water or field; **missing**: the reverse; **dark**: black blotches where the photo is not dark;
- **roads**: share of OSM road pixels that look like a road (drawing / render); **sat**: land/water and vegetation agreement with the satellite (blocks dense with edges, where buildings lean, count less).
Score: 1 structure + 2 land water + 1 class agreement + 4 invented + 2 missing + 20 dark + 0.5 road + 1 sat land water + 0.5 sat vegetation (deficits). Thresholds: photo-audit.config.json.

## Worst first

| # | Cell | Area | Score | Structure | Shift | Land/water | Classes | Invented | Missing | Dark | Roads d/r | Sat l/w | Sat veg | Reasons | Crop |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | x-36_y2 | inner-ring | 3.433 | 0.05 | -24,20 | 73.1 % | 25.8 % | 1.9 % | 29.3 % | 0.0 % | 0.85/0.82 | 90.2 % | 3.3 % | structure, orientation, missing | [crop](photo-audit/x-36_y2.jpg) |
| 2 | x-2_y-3 | river-forest | 2.816 | 0.63 | 4,0 | 47.5 % | 43.2 % | 1.9 % | 0.0 % | 0.0 % | - | 37.8 % | 0.0 % | water_invented | [crop](photo-audit/x-2_y-3.jpg) |
| 3 | x-5_y-1 | sonhos-boca | 2.782 | 0.31 | 8,4 | 65.0 % | 38.0 % | 0.0 % | 3.3 % | 0.0 % | - | 49.2 % | 0.0 % | orientation | [crop](photo-audit/x-5_y-1.jpg) |
| 4 | x0_y-12 | river-forest | 2.751 | 0.62 | 4,4 | 50.3 % | 41.3 % | 0.1 % | 0.6 % | 0.0 % | - | 29.3 % | 11.1 % | - | [crop](photo-audit/x0_y-12.jpg) |
| 5 | x-2_y1 | centro | 2.748 | 0.78 | 4,8 | 56.0 % | 48.4 % | 0.0 % | 2.5 % | 0.0 % | 0.70/0.87 | 24.6 % | 8.0 % | - | [crop](photo-audit/x-2_y1.jpg) |
| 6 | x-1_y1 | centro | 2.621 | 0.61 | 4,8 | 66.5 % | 41.9 % | 0.0 % | 14.7 % | 0.0 % | 0.85/0.87 | 40.7 % | 4.6 % | - | [crop](photo-audit/x-1_y1.jpg) |
| 7 | x2_y-14 | river-forest | 2.612 | 0.68 | 0,-4 | 54.9 % | 44.6 % | 0.0 % | 0.4 % | 0.0 % | - | 32.7 % | 5.0 % | - | [crop](photo-audit/x2_y-14.jpg) |
| 8 | x-7_y0 | sonhos-boca | 2.610 | 0.74 | 4,4 | 64.1 % | 30.5 % | 0.0 % | 0.5 % | 0.0 % | 0.08/0.59 | 55.9 % | 2.1 % | roads | [crop](photo-audit/x-7_y0.jpg) |
| 9 | x-3_y-4 | river-forest | 2.600 | 0.77 | 4,4 | 56.2 % | 35.1 % | 0.3 % | 0.4 % | 0.0 % | - | 44.3 % | 0.0 % | - | [crop](photo-audit/x-3_y-4.jpg) |
| 10 | x3_y-4 | inner-ring | 2.555 | 0.80 | 0,0 | 67.3 % | 11.5 % | 0.0 % | 0.1 % | 0.0 % | 0.55/0.65 | 53.4 % | 0.6 % | classes | [crop](photo-audit/x3_y-4.jpg) |
| 11 | x-8_y-7 | river-forest | 2.432 | 0.06 | -4,-4 | 90.3 % | 31.3 % | 0.0 % | 3.6 % | 0.0 % | - | 89.8 % | 0.0 % | structure, orientation | [crop](photo-audit/x-8_y-7.jpg) |
| 12 | x-1_y-7 | river-forest | 2.422 | 0.12 | 8,12 | 87.5 % | 27.7 % | 1.0 % | 0.4 % | 0.0 % | - | 85.8 % | 0.2 % | structure, orientation | [crop](photo-audit/x-1_y-7.jpg) |
| 13 | x4_y-15 | river-forest | 2.378 | 0.58 | 0,0 | 65.9 % | 35.5 % | 0.0 % | 1.9 % | 0.0 % | - | 47.6 % | 2.2 % | - | [crop](photo-audit/x4_y-15.jpg) |
| 14 | x2_y-4 | inner-ring | 2.362 | 0.22 | 0,0 | 89.9 % | 20.1 % | 0.4 % | 0.5 % | 0.0 % | 0.46/0.73 | 86.0 % | 0.7 % | structure, orientation | [crop](photo-audit/x2_y-4.jpg) |
| 15 | x3_y-16 | river-forest | 2.313 | 0.03 | 20,28 | 94.8 % | 37.2 % | 0.0 % | 4.2 % | 0.0 % | - | 93.9 % | 1.3 % | structure, orientation, shift | [crop](photo-audit/x3_y-16.jpg) |
| 16 | x23_y-3 | river-forest | 2.308 | 0.04 | -24,-16 | 91.5 % | 41.7 % | 0.9 % | 0.0 % | 0.0 % | - | 89.9 % | 0.0 % | structure, orientation | [crop](photo-audit/x23_y-3.jpg) |
| 17 | x3_y-17 | river-forest | 2.298 | 0.11 | -12,12 | 93.8 % | 38.2 % | 0.0 % | 10.2 % | 0.0 % | - | 92.3 % | 0.2 % | structure, orientation | [crop](photo-audit/x3_y-17.jpg) |
| 18 | x-6_y-6 | river-forest | 2.269 | 0.44 | 4,4 | 72.8 % | 24.8 % | 0.0 % | 0.5 % | 0.0 % | - | 66.5 % | 0.0 % | - | [crop](photo-audit/x-6_y-6.jpg) |
| 19 | x-13_y-10 | river-forest | 2.251 | -0.00 | 12,0 | 98.2 % | 42.9 % | 0.0 % | 5.9 % | 0.0 % | - | 97.3 % | 0.1 % | structure, orientation | [crop](photo-audit/x-13_y-10.jpg) |
| 20 | x-28_y-5 | river-forest | 2.239 | -0.01 | 0,-4 | 95.0 % | 43.7 % | 0.1 % | 0.9 % | 0.0 % | - | 94.7 % | 0.0 % | structure, orientation | [crop](photo-audit/x-28_y-5.jpg) |
| 21 | x-3_y-2 | sonhos-boca | 2.229 | 0.67 | 4,4 | 71.2 % | 34.8 % | 0.0 % | 0.9 % | 0.0 % | 0.78/0.94 | 57.2 % | 5.3 % | - | [crop](photo-audit/x-3_y-2.jpg) |
| 22 | x-25_y-5 | river-forest | 2.212 | 0.01 | 12,16 | 93.7 % | 50.4 % | 0.9 % | 0.1 % | 0.0 % | - | 93.4 % | 0.1 % | structure, orientation | [crop](photo-audit/x-25_y-5.jpg) |
| 23 | x17_y-6 | river-forest | 2.194 | 0.03 | -16,-16 | 92.8 % | 46.5 % | 0.4 % | 0.0 % | 0.0 % | - | 94.0 % | 0.0 % | structure, orientation | [crop](photo-audit/x17_y-6.jpg) |
| 24 | x23_y-2 | river-forest | 2.168 | 0.03 | 8,-4 | 95.8 % | 45.7 % | 1.9 % | 0.0 % | 0.0 % | - | 97.1 % | 0.0 % | structure, orientation | [crop](photo-audit/x23_y-2.jpg) |
| 25 | x-1_y-4 | river-forest | 2.158 | 0.06 | 20,32 | 98.6 % | 31.0 % | 0.5 % | 0.4 % | 0.0 % | - | 97.6 % | 0.0 % | structure, orientation, shift | [crop](photo-audit/x-1_y-4.jpg) |
| 26 | x-7_y-7 | river-forest | 2.156 | 0.04 | 8,-16 | 94.0 % | 45.3 % | 0.1 % | 0.3 % | 0.0 % | - | 94.7 % | 0.0 % | structure, orientation | [crop](photo-audit/x-7_y-7.jpg) |
| 27 | x-3_y-1 | centro | 2.127 | 0.85 | 0,8 | 69.5 % | 50.7 % | 0.0 % | 1.4 % | 0.0 % | 0.58/0.72 | 51.7 % | 12.1 % | - | [crop](photo-audit/x-3_y-1.jpg) |
| 28 | x-24_y-5 | river-forest | 2.121 | 0.04 | -8,32 | 93.7 % | 48.2 % | 0.0 % | 0.3 % | 0.0 % | - | 94.6 % | 0.1 % | structure, orientation, shift | [crop](photo-audit/x-24_y-5.jpg) |
| 29 | x-25_y-6 | river-forest | 2.114 | 0.04 | -4,0 | 94.9 % | 49.2 % | 0.1 % | 0.9 % | 0.0 % | - | 94.1 % | 0.1 % | structure, orientation | [crop](photo-audit/x-25_y-6.jpg) |
| 30 | x-21_y-6 | river-forest | 2.109 | 0.02 | 20,20 | 95.9 % | 48.2 % | 0.3 % | 0.0 % | 0.0 % | - | 96.5 % | 0.0 % | structure, orientation | [crop](photo-audit/x-21_y-6.jpg) |
| 31 | x-4_y0 | centro | 2.100 | 0.76 | 4,4 | 74.4 % | 45.6 % | 0.0 % | 2.2 % | 0.0 % | 0.69/0.83 | 37.8 % | 37.8 % | - | [crop](photo-audit/x-4_y0.jpg) |
| 32 | x0_y-9 | river-forest | 2.086 | 0.71 | 4,4 | 74.1 % | 36.0 % | 0.0 % | 1.5 % | 0.0 % | 0.53/0.73 | 60.7 % | 20.1 % | - | [crop](photo-audit/x0_y-9.jpg) |
| 33 | x-22_y-5 | river-forest | 2.080 | 0.00 | 0,-8 | 99.9 % | 44.3 % | 0.0 % | 1.1 % | 0.0 % | - | 100.0 % | 0.0 % | structure, orientation | [crop](photo-audit/x-22_y-5.jpg) |
| 34 | x4_y-16 | river-forest | 2.079 | 0.69 | 0,-4 | 75.2 % | 36.5 % | 0.1 % | 0.6 % | 0.0 % | - | 55.5 % | 2.9 % | - | [crop](photo-audit/x4_y-16.jpg) |
| 35 | x-29_y-6 | river-forest | 2.060 | 0.04 | 0,0 | 95.3 % | 50.8 % | 0.1 % | 0.0 % | 0.0 % | - | 95.5 % | 0.0 % | structure, orientation | [crop](photo-audit/x-29_y-6.jpg) |
| 36 | x22_y-3 | river-forest | 2.055 | 0.03 | 0,8 | 99.3 % | 45.0 % | 1.1 % | 0.0 % | 0.0 % | - | 99.5 % | 0.0 % | structure, orientation | [crop](photo-audit/x22_y-3.jpg) |
| 37 | x-31_y-6 | river-forest | 2.049 | 0.10 | 32,12 | 94.4 % | 43.1 % | 0.0 % | 0.4 % | 0.0 % | - | 94.2 % | 0.3 % | structure, orientation, shift | [crop](photo-audit/x-31_y-6.jpg) |
| 38 | x-30_y-6 | river-forest | 2.049 | 0.03 | 0,-16 | 95.6 % | 50.2 % | 0.0 % | 0.0 % | 0.0 % | - | 96.9 % | 0.0 % | structure, orientation | [crop](photo-audit/x-30_y-6.jpg) |
| 39 | x-29_y-5 | river-forest | 2.046 | 0.00 | 8,0 | 99.2 % | 47.8 % | 0.1 % | 0.1 % | 0.0 % | - | 99.3 % | 0.1 % | structure, orientation | [crop](photo-audit/x-29_y-5.jpg) |
| 40 | x-4_y-7 | river-forest | 2.036 | 0.01 | 20,0 | 99.6 % | 49.5 % | 0.0 % | 1.5 % | 0.0 % | - | 99.4 % | 0.0 % | structure, orientation | [crop](photo-audit/x-4_y-7.jpg) |
| 41 | x-59_y0 | south-strip | 2.034 | 0.37 | 4,4 | 91.0 % | 12.2 % | 0.0 % | 4.1 % | 0.0 % | - | 87.4 % | 0.0 % | classes | [crop](photo-audit/x-59_y0.jpg) |
| 42 | x-5_y2 | sonhos-boca | 2.031 | 0.70 | 4,4 | 79.5 % | 31.4 % | 0.0 % | 11.7 % | 0.0 % | 0.71/0.89 | 86.2 % | 4.6 % | - |  |
| 43 | x-5_y1 | sonhos-boca | 2.020 | 0.81 | 4,4 | 82.5 % | 52.5 % | 0.0 % | 0.5 % | 0.0 % | 0.75/0.89 | 37.4 % | 2.8 % | - |  |
| 44 | x2_y-17 | river-forest | 1.992 | 0.06 | 12,-8 | 99.9 % | 47.3 % | 0.0 % | 3.6 % | 0.0 % | - | 99.8 % | 0.1 % | structure, orientation | [crop](photo-audit/x2_y-17.jpg) |
| 45 | x4_y-17 | river-forest | 1.871 | 0.17 | -28,32 | 99.5 % | 46.4 % | 0.0 % | 7.6 % | 0.0 % | - | 99.1 % | 0.7 % | structure, orientation, shift | [crop](photo-audit/x4_y-17.jpg) |
| 46 | x0_y-5 | river-forest | 1.863 | 0.45 | 8,0 | 86.4 % | 21.9 % | 0.0 % | 0.8 % | 0.0 % | 0.79/0.83 | 82.2 % | 0.5 % | - |  |
| 47 | x-7_y1 | sonhos-boca | 1.836 | 0.79 | 0,-4 | 81.7 % | 45.6 % | 0.0 % | 0.5 % | 0.0 % | 0.51/0.67 | 65.9 % | 0.5 % | - |  |
| 48 | x-24_y-6 | river-forest | 1.826 | 0.14 | 12,-4 | 97.6 % | 47.0 % | 0.0 % | 0.0 % | 0.0 % | - | 98.2 % | 0.0 % | structure, orientation | [crop](photo-audit/x-24_y-6.jpg) |
| 49 | x-1_y-3 | inner-ring | 1.825 | 0.24 | 0,0 | 99.0 % | 23.0 % | 0.1 % | 0.0 % | 0.0 % | - | 99.0 % | 0.0 % | structure | [crop](photo-audit/x-1_y-3.jpg) |
| 50 | x-6_y0 | sonhos-boca | 1.811 | 0.68 | 4,4 | 86.1 % | 32.0 % | 0.0 % | 1.8 % | 0.0 % | 0.13/0.49 | 83.0 % | 6.1 % | roads | [crop](photo-audit/x-6_y0.jpg) |
| 51 | x1_y-6 | inner-ring | 1.786 | 0.34 | 4,8 | 95.1 % | 20.7 % | 0.0 % | 0.8 % | 0.0 % | - | 93.2 % | 0.0 % | - |  |
| 52 | x-28_y-6 | river-forest | 1.736 | 0.16 | 0,-4 | 98.3 % | 50.5 % | 0.1 % | 0.0 % | 0.0 % | - | 98.4 % | 0.0 % | structure, orientation | [crop](photo-audit/x-28_y-6.jpg) |
| 53 | x7_y1 | inner-ring | 1.726 | 0.76 | 0,4 | 85.6 % | 38.1 % | 0.0 % | 7.9 % | 0.0 % | 0.75/0.91 | 85.7 % | 12.9 % | - |  |
| 54 | x5_y1 | inner-ring | 1.694 | 0.64 | 4,8 | 86.8 % | 40.1 % | 0.0 % | 10.5 % | 0.0 % | 0.70/0.90 | 89.0 % | 17.2 % | - |  |
| 55 | x-8_y0 | sonhos-boca | 1.685 | 0.81 | 0,-4 | 88.3 % | 38.3 % | 0.0 % | 0.1 % | 0.0 % | 0.22/0.57 | 83.0 % | 2.4 % | roads | [crop](photo-audit/x-8_y0.jpg) |
| 56 | x3_y-3 | inner-ring | 1.655 | 0.77 | 4,0 | 94.8 % | 18.4 % | 0.0 % | 0.9 % | 0.0 % | 0.65/0.84 | 87.3 % | 0.8 % | classes | [crop](photo-audit/x3_y-3.jpg) |
| 57 | x2_y-3 | inner-ring | 1.649 | 0.73 | 0,0 | 91.9 % | 19.9 % | 0.0 % | 0.3 % | 0.0 % | 0.66/0.84 | 87.6 % | 7.3 % | classes | [crop](photo-audit/x2_y-3.jpg) |
| 58 | x0_y1 | centro | 1.611 | 0.71 | 4,8 | 86.8 % | 48.2 % | 0.0 % | 9.6 % | 0.0 % | 0.86/0.90 | 82.3 % | 11.7 % | - |  |
| 59 | x-5_y0 | sonhos-boca | 1.599 | 0.59 | 0,4 | 25.3 % | 41.1 % | 0.0 % | 3.6 % | 0.0 % | 0.37/0.81 | 9.5 % | 4.8 % | - |  |
| 60 | x4_y-14 | river-forest | 1.550 | 0.40 | 4,8 | 94.2 % | 32.8 % | 0.1 % | 0.9 % | 0.0 % | - | 89.9 % | 11.6 % | - |  |
| 61 | x4_y1 | centro | 1.544 | 0.60 | 4,4 | 89.8 % | 42.5 % | 0.0 % | 6.1 % | 0.0 % | 0.72/0.82 | 87.6 % | 5.4 % | - |  |
| 62 | x-5_y-2 | sonhos-boca | 1.532 | 0.53 | 0,-4 | 95.4 % | 14.3 % | 0.0 % | 1.1 % | 0.0 % | - | 94.0 % | 0.0 % | classes | [crop](photo-audit/x-5_y-2.jpg) |
| 63 | x-5_y-3 | sonhos-boca | 1.524 | 0.69 | 0,4 | 95.5 % | 18.5 % | 0.0 % | 0.0 % | 0.0 % | 0.67/0.84 | 95.9 % | 1.7 % | classes | [crop](photo-audit/x-5_y-3.jpg) |
| 64 | x4_y-3 | inner-ring | 1.519 | 0.88 | 4,4 | 94.7 % | 27.7 % | 0.0 % | 0.3 % | 0.0 % | 0.79/0.92 | 87.9 % | 0.6 % | - |  |
| 65 | x-7_y-1 | sonhos-boca | 1.502 | 0.51 | 0,-12 | 91.9 % | 25.8 % | 0.0 % | 0.1 % | 0.0 % | - | 90.5 % | 0.0 % | - |  |
| 66 | x-4_y1 | sonhos-boca | 1.489 | 0.83 | 4,4 | 36.5 % | 47.4 % | 0.0 % | 1.0 % | 0.0 % | 0.61/0.81 | 10.4 % | 0.6 % | - |  |
| 67 | x-6_y-2 | sonhos-boca | 1.472 | 0.65 | 0,-4 | 96.6 % | 14.7 % | 0.0 % | 0.1 % | 0.0 % | - | 95.2 % | 0.0 % | classes | [crop](photo-audit/x-6_y-2.jpg) |
| 68 | x-1_y-5 | river-forest | 1.462 | 0.55 | 4,4 | 95.5 % | 19.4 % | 0.0 % | 0.3 % | 0.0 % | - | 93.9 % | 0.0 % | classes | [crop](photo-audit/x-1_y-5.jpg) |
| 69 | x6_y1 | inner-ring | 1.456 | 0.74 | 4,4 | 89.9 % | 44.0 % | 0.3 % | 5.9 % | 0.0 % | 0.81/0.87 | 89.5 % | 14.1 % | - |  |
| 70 | x-6_y1 | sonhos-boca | 1.419 | 0.65 | 8,4 | 92.3 % | 48.8 % | 0.0 % | 0.6 % | 0.0 % | 0.66/0.83 | 83.6 % | 1.5 % | - |  |
| 71 | x-6_y-1 | sonhos-boca | 1.418 | 0.72 | 0,-4 | 94.9 % | 26.0 % | 0.0 % | 0.3 % | 0.0 % | - | 92.9 % | 0.0 % | - |  |
| 72 | x-4_y-3 | sonhos-boca | 1.393 | 0.81 | 0,-4 | 97.5 % | 19.1 % | 0.0 % | 0.0 % | 0.0 % | 0.81/0.81 | 96.8 % | 0.1 % | classes | [crop](photo-audit/x-4_y-3.jpg) |
| 73 | x3_y1 | centro | 1.372 | 0.71 | 4,8 | 92.5 % | 43.9 % | 0.0 % | 5.4 % | 0.0 % | 0.83/0.91 | 94.6 % | 8.2 % | - |  |
| 74 | x1_y1 | centro | 1.369 | 0.69 | 4,8 | 92.2 % | 45.7 % | 0.0 % | 2.2 % | 0.0 % | 0.76/0.87 | 87.9 % | 10.1 % | - |  |
| 75 | x0_y-4 | river-forest | 1.363 | 0.68 | 0,0 | 98.6 % | 18.6 % | 0.0 % | 0.1 % | 0.0 % | 0.76/0.55 | 98.2 % | 0.0 % | classes | [crop](photo-audit/x0_y-4.jpg) |
| 76 | x-1_y-6 | river-forest | 1.352 | 0.80 | 0,0 | 95.9 % | 27.8 % | 0.0 % | 0.0 % | 0.0 % | - | 95.2 % | 0.0 % | - |  |
| 77 | x0_y-3 | inner-ring | 1.345 | 0.48 | -4,-8 | 98.7 % | 22.3 % | 0.0 % | 0.1 % | 0.0 % | 0.82/0.71 | 99.2 % | 0.1 % | - |  |
| 78 | x1_y-5 | inner-ring | 1.335 | 0.74 | -4,-4 | 98.2 % | 22.8 % | 0.0 % | 0.1 % | 0.0 % | 0.18/0.35 | 97.6 % | 0.0 % | - |  |
| 79 | x-4_y-1 | sonhos-boca | 1.331 | 0.67 | 8,8 | 26.7 % | 44.4 % | 0.0 % | 1.1 % | 0.0 % | - | 16.1 % | 1.5 % | - |  |
| 80 | x2_y1 | centro | 1.330 | 0.72 | 4,8 | 91.9 % | 47.5 % | 0.0 % | 2.4 % | 0.0 % | 0.83/0.91 | 90.6 % | 8.2 % | - |  |
| 81 | x2_y-5 | inner-ring | 1.328 | 0.55 | -4,-8 | 99.1 % | 21.1 % | 0.0 % | 0.3 % | 0.0 % | - | 98.4 % | 0.0 % | - |  |
| 82 | x-4_y-2 | sonhos-boca | 1.326 | 0.71 | 0,-4 | 99.2 % | 23.8 % | 0.0 % | 0.4 % | 0.0 % | 0.79/0.86 | 99.1 % | 0.7 % | - |  |
| 83 | x-2_y-2 | centro | 1.315 | 0.79 | 8,8 | 50.8 % | 48.6 % | 0.1 % | 3.6 % | 0.0 % | 0.65/0.90 | 25.5 % | 12.2 % | - |  |
| 84 | x1_y-4 | inner-ring | 1.313 | 0.75 | 0,-4 | 99.9 % | 19.1 % | 0.0 % | 0.0 % | 0.0 % | 0.67/0.67 | 100.0 % | 0.0 % | classes | [crop](photo-audit/x1_y-4.jpg) |
| 85 | x-3_y1 | sonhos-boca | 1.294 | 0.73 | 4,4 | 43.9 % | 36.5 % | 0.0 % | 3.1 % | 0.0 % | 0.88/0.95 | 23.4 % | 1.9 % | - |  |
| 86 | x1_y-3 | inner-ring | 1.282 | 0.70 | 4,4 | 99.0 % | 28.9 % | 0.0 % | 0.1 % | 0.0 % | 0.38/0.54 | 98.7 % | 8.9 % | - |  |
| 87 | x5_y-3 | inner-ring | 1.267 | 0.79 | 4,4 | 97.5 % | 45.3 % | 0.0 % | 0.5 % | 0.0 % | 0.76/0.92 | 88.9 % | 6.4 % | - |  |
| 88 | x18_y-5 | river-forest | 1.265 | 0.75 | 0,0 | 96.4 % | 35.0 % | 0.0 % | 0.0 % | 0.0 % | - | 95.7 % | 0.0 % | - |  |
| 89 | x-2_y-5 | river-forest | 1.245 | 0.75 | 4,4 | 35.4 % | 43.9 % | 0.0 % | 0.3 % | 0.0 % | - | 25.5 % | 0.0 % | - |  |
| 90 | x-3_y-3 | river-forest | 1.242 | 0.81 | 0,-4 | 46.2 % | 37.0 % | 0.0 % | 0.4 % | 0.0 % | - | 25.7 % | 0.1 % | - |  |
| 91 | x-2_y-4 | river-forest | 1.240 | 0.74 | 0,-4 | 100.0 % | 26.1 % | 0.0 % | 0.0 % | 0.0 % | - | 99.9 % | 0.0 % | - |  |
| 92 | x-3_y0 | centro | 1.238 | 0.85 | 4,4 | 97.4 % | 49.3 % | 0.0 % | 1.0 % | 0.0 % | 0.77/0.88 | 85.2 % | 8.9 % | - |  |
| 93 | x7_y0 | inner-ring | 1.204 | 0.77 | 4,4 | 97.1 % | 49.4 % | 0.0 % | 0.8 % | 0.0 % | 0.79/0.89 | 91.0 % | 3.0 % | - |  |
| 94 | x-1_y0 | centro | 1.088 | 0.69 | 4,4 | 98.4 % | 52.1 % | 0.3 % | 1.8 % | 0.0 % | 0.88/0.76 | 93.3 % | 7.3 % | - |  |
| 95 | x-3_y2 | sonhos-boca | 1.069 | 0.16 | 0,0 | 30.9 % | 23.9 % | 0.0 % | 38.4 % | 0.0 % | - | 42.8 % | 0.6 % | - |  |
| 96 | x0_y0 | centro | 1.061 | 0.73 | 4,4 | 97.1 % | 51.5 % | 0.0 % | 1.8 % | 0.0 % | 0.80/0.80 | 93.5 % | 16.5 % | - |  |
| 97 | x-2_y0 | centro | 1.060 | 0.75 | 0,4 | 97.5 % | 47.9 % | 0.0 % | 1.8 % | 0.0 % | 0.81/0.87 | 97.0 % | 21.5 % | - |  |
| 98 | x5_y0 | inner-ring | 1.050 | 0.66 | 4,4 | 99.6 % | 50.5 % | 0.0 % | 1.8 % | 0.0 % | 0.78/0.88 | 100.0 % | 7.7 % | - |  |
| 99 | x-2_y-1 | centro | 1.047 | 0.64 | 4,8 | 97.5 % | 45.0 % | 0.0 % | 1.8 % | 0.0 % | 0.73/0.74 | 96.5 % | 25.4 % | - |  |
| 100 | x6_y-1 | inner-ring | 1.046 | 0.86 | 4,4 | 99.6 % | 47.6 % | 0.0 % | 1.4 % | 0.0 % | 0.84/0.88 | 99.3 % | 8.1 % | - |  |
| 101 | x4_y0 | centro | 1.034 | 0.79 | 4,4 | 98.4 % | 56.1 % | 0.0 % | 0.5 % | 0.0 % | 0.79/0.90 | 97.2 % | 5.4 % | - |  |
| 102 | x5_y-2 | inner-ring | 1.031 | 0.79 | 4,4 | 99.6 % | 53.0 % | 0.0 % | 0.1 % | 0.0 % | 0.80/0.94 | 99.1 % | 5.8 % | - |  |
| 103 | x2_y0 | centro | 1.026 | 0.72 | 4,4 | 98.6 % | 56.9 % | 0.0 % | 1.0 % | 0.0 % | 0.79/0.88 | 96.4 % | 6.7 % | - |  |
| 104 | x0_y-2 | centro | 1.026 | 0.78 | 4,4 | 98.7 % | 56.4 % | 0.0 % | 1.5 % | 0.0 % | 0.90/0.90 | 95.8 % | 2.2 % | - |  |
| 105 | x-2_y2 | sonhos-boca | 1.007 | 0.08 | 4,4 | 32.8 % | 39.1 % | 0.0 % | 33.4 % | 0.0 % | - | 48.9 % | 0.8 % | - |  |
| 106 | x-1_y-2 | centro | 0.997 | 0.81 | 4,4 | 99.6 % | 54.6 % | 0.0 % | 0.5 % | 0.0 % | 0.85/0.90 | 98.8 % | 2.2 % | - |  |
| 107 | x-1_y2 | centro | 0.993 | -0.03 | -32,32 | 0.5 % | 39.3 % | 0.0 % | 19.0 % | 0.0 % | - | 0.7 % | - | - |  |
| 108 | x2_y2 | centro | 0.992 | 0.06 | -32,-32 | 36.4 % | 43.9 % | 0.0 % | 28.1 % | 0.0 % | - | 50.8 % | 0.0 % | - |  |
| 109 | x7_y-1 | inner-ring | 0.988 | 0.81 | 4,4 | 99.9 % | 54.1 % | 0.0 % | 1.4 % | 0.0 % | 0.85/0.95 | 99.8 % | 10.1 % | - |  |
| 110 | x3_y0 | centro | 0.986 | 0.64 | 4,4 | 97.4 % | 55.6 % | 0.0 % | 0.8 % | 0.0 % | 0.86/0.92 | 90.7 % | 29.5 % | - |  |
| 111 | x8_y0 | inner-ring | 0.983 | 0.82 | 4,4 | 99.9 % | 51.7 % | 0.0 % | 1.0 % | 0.0 % | 0.85/0.89 | 99.0 % | 10.4 % | - |  |
| 112 | x5_y-1 | inner-ring | 0.978 | 0.78 | 4,4 | 97.5 % | 57.6 % | 0.1 % | 0.8 % | 0.0 % | 0.81/0.84 | 92.7 % | 21.0 % | - |  |
| 113 | x6_y0 | inner-ring | 0.977 | 0.76 | 4,4 | 99.0 % | 50.7 % | 0.1 % | 0.6 % | 0.0 % | 0.90/0.90 | 98.1 % | 14.6 % | - |  |
| 114 | x3_y-2 | centro | 0.972 | 0.73 | 4,4 | 99.9 % | 59.4 % | 0.0 % | 0.5 % | 0.0 % | 0.81/0.93 | 99.6 % | 2.5 % | - |  |
| 115 | x1_y0 | centro | 0.972 | 0.78 | 4,4 | 97.3 % | 53.1 % | 0.0 % | 1.5 % | 0.0 % | 0.86/0.91 | 95.4 % | 30.5 % | - |  |
| 116 | x-1_y-1 | centro | 0.961 | 0.77 | 4,4 | 100.0 % | 54.6 % | 0.0 % | 1.3 % | 0.0 % | 0.79/0.83 | 100.0 % | 8.1 % | - |  |
| 117 | x4_y-2 | centro | 0.940 | 0.76 | 4,4 | 99.6 % | 55.9 % | 0.0 % | 1.0 % | 0.0 % | 0.81/0.87 | 99.8 % | 12.4 % | - |  |
| 118 | x3_y-1 | centro | 0.928 | 0.82 | 4,4 | 99.1 % | 57.0 % | 0.0 % | 0.9 % | 0.0 % | 0.87/0.88 | 99.6 % | 9.3 % | - |  |
| 119 | x-4_y3 | sonhos-boca | 0.926 | 0.27 | 4,4 | 44.3 % | 54.7 % | 0.0 % | 13.9 % | 0.0 % | - | 55.8 % | 3.2 % | - |  |
| 120 | x6_y-2 | inner-ring | 0.837 | 0.83 | 4,4 | 99.9 % | 56.9 % | 0.0 % | 0.1 % | 0.0 % | 0.91/0.96 | 100.0 % | 25.1 % | - |  |
| 121 | x4_y-1 | centro | 0.836 | 0.73 | 4,4 | 100.0 % | 63.1 % | 0.0 % | 0.9 % | 0.0 % | 0.83/0.90 | 100.0 % | 17.2 % | - |  |
| 122 | x-4_y2 | sonhos-boca | 0.831 | 0.56 | 4,4 | 61.9 % | 11.6 % | 0.0 % | 18.2 % | 0.0 % | 0.70/0.91 | 76.3 % | 1.9 % | - |  |
| 123 | x4_y2 | centro | 0.825 | 0.08 | 28,-32 | 51.2 % | 53.5 % | 0.0 % | 23.7 % | 0.0 % | - | 67.5 % | 0.0 % | - |  |
| 124 | x1_y-2 | centro | 0.819 | 0.82 | 4,4 | 98.7 % | 58.3 % | 0.0 % | 0.5 % | 0.0 % | 0.86/0.92 | 97.5 % | 37.6 % | - |  |
| 125 | x0_y-1 | centro | 0.819 | 0.83 | 4,4 | 100.0 % | 58.0 % | 0.0 % | 1.4 % | 0.0 % | 0.79/0.87 | 100.0 % | 33.9 % | - |  |
| 126 | x2_y-1 | centro | 0.818 | 0.77 | 4,4 | 99.0 % | 60.3 % | 0.0 % | 0.5 % | 0.0 % | 0.80/0.85 | 98.4 % | 30.2 % | - |  |
| 127 | x0_y2 | centro | 0.811 | 0.01 | -32,16 | 10.9 % | 29.7 % | 0.0 % | 43.0 % | 0.0 % | - | 18.9 % | - | - |  |
| 128 | x1_y2 | centro | 0.798 | 0.06 | -4,-32 | 43.7 % | 43.5 % | 0.0 % | 33.9 % | 0.0 % | - | 70.2 % | 0.0 % | - |  |
| 129 | x2_y-2 | centro | 0.792 | 0.84 | 4,4 | 99.7 % | 59.8 % | 0.0 % | 0.8 % | 0.0 % | 0.89/0.94 | 99.9 % | 31.5 % | - |  |
| 130 | x1_y-1 | centro | 0.763 | 0.85 | 4,4 | 99.9 % | 62.5 % | 0.0 % | 0.1 % | 0.0 % | 0.80/0.89 | 99.9 % | 32.8 % | - |  |
| 131 | x-49_y3 | south-strip | 0.753 | 0.01 | -24,20 | 58.6 % | 23.9 % | 0.1 % | 25.4 % | 0.0 % | - | 75.2 % | 0.0 % | - |  |
| 132 | x-34_y2 | inner-ring | 0.625 | -0.03 | -32,-32 | 67.9 % | 28.9 % | 0.3 % | 22.6 % | 0.0 % | - | 84.6 % | 7.9 % | - |  |
| 133 | x5_y2 | inner-ring | 0.621 | 0.17 | -32,-16 | 70.6 % | 65.9 % | 0.0 % | 15.4 % | 0.0 % | - | 87.9 % | 0.0 % | - |  |
| 134 | x-6_y2 | sonhos-boca | 0.619 | 0.42 | 0,0 | 66.1 % | 22.3 % | 0.0 % | 20.0 % | 0.0 % | 0.89/0.93 | 82.8 % | 15.0 % | - |  |
| 135 | x6_y2 | inner-ring | 0.602 | 0.08 | 0,-28 | 72.2 % | 67.5 % | 0.0 % | 17.7 % | 0.0 % | - | 89.8 % | 0.0 % | - |  |
| 136 | x3_y2 | centro | 0.598 | 0.01 | 8,-12 | 73.6 % | 69.1 % | 0.0 % | 19.3 % | 0.0 % | - | 90.2 % | 0.0 % | - |  |
| 137 | x-5_y3 | sonhos-boca | 0.596 | 0.13 | -8,0 | 70.8 % | 64.0 % | 0.0 % | 17.7 % | 0.0 % | - | 90.4 % | 0.0 % | - |  |

## Crops of suspect cells

### x-36_y2 (structure, orientation, missing)

![x-36_y2](photo-audit/x-36_y2.jpg)

### x-2_y-3 (water_invented)

![x-2_y-3](photo-audit/x-2_y-3.jpg)

### x-5_y-1 (orientation)

![x-5_y-1](photo-audit/x-5_y-1.jpg)

### x-7_y0 (roads)

![x-7_y0](photo-audit/x-7_y0.jpg)

### x3_y-4 (classes)

![x3_y-4](photo-audit/x3_y-4.jpg)

### x-8_y-7 (structure, orientation)

![x-8_y-7](photo-audit/x-8_y-7.jpg)

### x-1_y-7 (structure, orientation)

![x-1_y-7](photo-audit/x-1_y-7.jpg)

### x2_y-4 (structure, orientation)

![x2_y-4](photo-audit/x2_y-4.jpg)

### x3_y-16 (structure, orientation, shift)

![x3_y-16](photo-audit/x3_y-16.jpg)

### x23_y-3 (structure, orientation)

![x23_y-3](photo-audit/x23_y-3.jpg)

### x3_y-17 (structure, orientation)

![x3_y-17](photo-audit/x3_y-17.jpg)

### x-13_y-10 (structure, orientation)

![x-13_y-10](photo-audit/x-13_y-10.jpg)

### x-28_y-5 (structure, orientation)

![x-28_y-5](photo-audit/x-28_y-5.jpg)

### x-25_y-5 (structure, orientation)

![x-25_y-5](photo-audit/x-25_y-5.jpg)

### x17_y-6 (structure, orientation)

![x17_y-6](photo-audit/x17_y-6.jpg)

### x23_y-2 (structure, orientation)

![x23_y-2](photo-audit/x23_y-2.jpg)

### x-1_y-4 (structure, orientation, shift)

![x-1_y-4](photo-audit/x-1_y-4.jpg)

### x-7_y-7 (structure, orientation)

![x-7_y-7](photo-audit/x-7_y-7.jpg)

### x-24_y-5 (structure, orientation, shift)

![x-24_y-5](photo-audit/x-24_y-5.jpg)

### x-25_y-6 (structure, orientation)

![x-25_y-6](photo-audit/x-25_y-6.jpg)

### x-21_y-6 (structure, orientation)

![x-21_y-6](photo-audit/x-21_y-6.jpg)

### x-22_y-5 (structure, orientation)

![x-22_y-5](photo-audit/x-22_y-5.jpg)

### x-29_y-6 (structure, orientation)

![x-29_y-6](photo-audit/x-29_y-6.jpg)

### x22_y-3 (structure, orientation)

![x22_y-3](photo-audit/x22_y-3.jpg)

### x-31_y-6 (structure, orientation, shift)

![x-31_y-6](photo-audit/x-31_y-6.jpg)

### x-30_y-6 (structure, orientation)

![x-30_y-6](photo-audit/x-30_y-6.jpg)

### x-29_y-5 (structure, orientation)

![x-29_y-5](photo-audit/x-29_y-5.jpg)

### x-4_y-7 (structure, orientation)

![x-4_y-7](photo-audit/x-4_y-7.jpg)

### x-59_y0 (classes)

![x-59_y0](photo-audit/x-59_y0.jpg)

### x2_y-17 (structure, orientation)

![x2_y-17](photo-audit/x2_y-17.jpg)

### x4_y-17 (structure, orientation, shift)

![x4_y-17](photo-audit/x4_y-17.jpg)

### x-24_y-6 (structure, orientation)

![x-24_y-6](photo-audit/x-24_y-6.jpg)

### x-1_y-3 (structure)

![x-1_y-3](photo-audit/x-1_y-3.jpg)

### x-6_y0 (roads)

![x-6_y0](photo-audit/x-6_y0.jpg)

### x-28_y-6 (structure, orientation)

![x-28_y-6](photo-audit/x-28_y-6.jpg)

### x-8_y0 (roads)

![x-8_y0](photo-audit/x-8_y0.jpg)

### x3_y-3 (classes)

![x3_y-3](photo-audit/x3_y-3.jpg)

### x2_y-3 (classes)

![x2_y-3](photo-audit/x2_y-3.jpg)

### x-5_y-2 (classes)

![x-5_y-2](photo-audit/x-5_y-2.jpg)

### x-5_y-3 (classes)

![x-5_y-3](photo-audit/x-5_y-3.jpg)

### x-6_y-2 (classes)

![x-6_y-2](photo-audit/x-6_y-2.jpg)

### x-1_y-5 (classes)

![x-1_y-5](photo-audit/x-1_y-5.jpg)

### x-4_y-3 (classes)

![x-4_y-3](photo-audit/x-4_y-3.jpg)

### x0_y-4 (classes)

![x0_y-4](photo-audit/x0_y-4.jpg)

### x1_y-4 (classes)

![x1_y-4](photo-audit/x1_y-4.jpg)

## Runs

| Run | Audited | Failed | 3D roots | 2D tiles | Est. $ | Stop |
|---|---|---|---|---|---|---|
| [46210159025-1](https://github.com/jonathanperis/itaverso/actions/runs/46210159025) | 14 | 0 | 1 | 124 | 0.080 | - |
| [46211756077-1](https://github.com/jonathanperis/itaverso/actions/runs/46211756077) | 100 | 0 | 4 | 462 | 0.301 | - |
| [46217671190-1](https://github.com/jonathanperis/itaverso/actions/runs/46217671190) | 36 | 0 | 2 | 350 | 0.222 | - |

Attribution: 3D base data: Google. Image model: xAI Grok Imagine. Compared with: 3D base data and 2D satellite: Google (transient, never stored). Roads and water: © OpenStreetMap contributors, ODbL 1.0.
