/// The built-in demo network: three connected roads (MainStreet with 10
/// points, a CrossStreet branching off it, and a closed LoopRoad) —
/// the same JSON format the viewer accepts via `--json`.
pub const DEMO_JSON: &str = r#"
{
  "project": "Godot-style Road Network Demo",
  "camera": {
    "azimuth": -40,
    "elevation": 30,
    "distance": 38,
    "fov": 70,
    "target": [2, 0, 0],
    "selected": "MainStreet.4"
  },
  "grid": { "extent": 220, "minor": 1, "major": 10 },
  "roads": [
    {
      "name": "MainStreet",
      "lanes_count": 2,
      "lane_width": 3.5,
      "markings": {
        "center": "yellow_double",
        "edges": true,
        "dividers": true,
        "dash_len": 3.0,
        "gap": 3.0
      },
      "cap_start": true,
      "cap_end": true,
      "closed": false,
      "points": [
        [-32, 0, -14],
        [-24, 0, -10],
        [-16, 0, -8],
        [-8, 0, -8.5],
        [0, 0, -6],
        [8, 0, -2],
        [14, 0, 3],
        [20, 0, 6],
        [26, 0, 9],
        [30, 0, 12]
      ]
    },
    {
      "name": "CrossStreet",
      "lanes_count": 1,
      "lane_width": 3.5,
      "markings": {
        "center": "yellow_single",
        "edges": true,
        "dividers": false,
        "dash_len": 3.0,
        "gap": 3.0
      },
      "cap_start": false,
      "cap_end": false,
      "closed": false,
      "points": [
        [0, 0, -6],
        [2, 0, -14],
        [4, 0, -24],
        [6, 0, -34]
      ]
    },
    {
      "name": "LoopRoad",
      "lanes_count": 1,
      "lane_width": 3.5,
      "markings": {
        "center": "white_dashed",
        "edges": true,
        "dividers": false,
        "dash_len": 3.0,
        "gap": 3.0
      },
      "cap_start": false,
      "cap_end": false,
      "closed": true,
      "points": [
        [26, 0, 9],
        [33, 0, 7],
        [38, 0, 3],
        [40, 0, -2],
        [38, 0, -7],
        [33, 0, -10],
        [27, 0, -9],
        [23, 0, -5],
        [22, 0, 0],
        [23, 0, 6]
      ]
    }
  ],
  "script": [
    { "action": "follow_road", "road": "MainStreet", "speed": 7.0 }
  ]
}
"#;
