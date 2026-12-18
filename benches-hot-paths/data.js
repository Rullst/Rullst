window.BENCHMARK_DATA = {
  "lastUpdate": 1797619320324,
  "repoUrl": "https://github.com/Rullst/Rullst",
  "entries": {
    "Rullst 13.1 Hot Paths Benchmark": [
      {
        "commit": {
          "author": {
            "email": "37526748+venelouis@users.noreply.github.com",
            "name": "@venelouis",
            "username": "venelouis"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "0950704f735658ae68cda7734cd5d20d2145f4fb",
          "message": "Merge pull request #1004 from Rullst/perf/v13-1-hot-path-benches\n\nperf(core): benchmark the 13.1 hot paths with a same-run ratio gate",
          "timestamp": "2026-12-17T20:30:46-03:00",
          "tree_id": "0d91134cbefa7347097a14b8ed2f3d5ececbb147",
          "url": "https://github.com/Rullst/Rullst/commit/0950704f735658ae68cda7734cd5d20d2145f4fb"
        },
        "date": 1797551077179,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1145403,
            "range": "± 2441",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 30329,
            "range": "± 100",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3090,
            "range": "± 52",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 3810,
            "range": "± 135",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1331,
            "range": "± 36",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 898991,
            "range": "± 8433",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 919205,
            "range": "± 3070",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2186465,
            "range": "± 7558",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 6364846,
            "range": "± 10802",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 9391179,
            "range": "± 92937",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 9781946,
            "range": "± 17251",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 23161160,
            "range": "± 36621",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 66996683,
            "range": "± 731616",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 25012294,
            "range": "± 79222",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 72500097,
            "range": "± 51663",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 90585629,
            "range": "± 567133",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 257652110,
            "range": "± 4189761",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 102,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 101,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 35,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 91,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 72,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1838,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1665,
            "range": "± 19",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 2074,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 638,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 3252,
            "range": "± 24",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 2666,
            "range": "± 25",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 717,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 3597,
            "range": "± 19",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3097,
            "range": "± 28",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 741,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 3799,
            "range": "± 19",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 3260,
            "range": "± 41",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 840,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 3937,
            "range": "± 27",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 3287,
            "range": "± 31",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1227,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 6144,
            "range": "± 415",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 5614,
            "range": "± 177",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1545,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 8248,
            "range": "± 49",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 8883,
            "range": "± 104",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "37526748+venelouis@users.noreply.github.com",
            "name": "@venelouis",
            "username": "venelouis"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "1c14698cc6a3e5f04f72fd90b403d1c230361b85",
          "message": "Merge pull request #1009 from Rullst/docs/site-upgrade-steps-hot-paths\n\ndocs(site): add the 13.0 to 13.1 upgrade steps and the hot-path benchmark link",
          "timestamp": "2026-12-17T21:04:16-03:00",
          "tree_id": "d6db18f08e91b9df4207dc768b3223d9edfe7d55",
          "url": "https://github.com/Rullst/Rullst/commit/1c14698cc6a3e5f04f72fd90b403d1c230361b85"
        },
        "date": 1797553129061,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1145791,
            "range": "± 14841",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 30252,
            "range": "± 1062",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 3084,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 3784,
            "range": "± 123",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1340,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 889247,
            "range": "± 5672",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 920851,
            "range": "± 6994",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 2197337,
            "range": "± 10829",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 6392686,
            "range": "± 61839",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 9445144,
            "range": "± 57859",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 9851067,
            "range": "± 169337",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 23305924,
            "range": "± 52852",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 67426922,
            "range": "± 772446",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 25094274,
            "range": "± 111630",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 72843309,
            "range": "± 102317",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 90697517,
            "range": "± 609360",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 258838104,
            "range": "± 645257",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 102,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 101,
            "range": "± 3",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 35,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 91,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 72,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1786,
            "range": "± 20",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1688,
            "range": "± 42",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 2087,
            "range": "± 62",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 620,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 3314,
            "range": "± 30",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 2648,
            "range": "± 62",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 706,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 3549,
            "range": "± 32",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 3087,
            "range": "± 19",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 720,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 3737,
            "range": "± 37",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 3172,
            "range": "± 176",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 825,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 3872,
            "range": "± 30",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 3272,
            "range": "± 69",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 1225,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 6092,
            "range": "± 95",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 5575,
            "range": "± 100",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1510,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 8360,
            "range": "± 38",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 8946,
            "range": "± 138",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "37526748+venelouis@users.noreply.github.com",
            "name": "@venelouis",
            "username": "venelouis"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "527e2e054925d4b739c674ee59bde7459baa29d8",
          "message": "chore(github): list the Rullst organization in GitHub Sponsors funding (#1024)\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-18T15:27:05-03:00",
          "tree_id": "63cf742393bd2ce95a2bcbf458ec4f731b0bf64e",
          "url": "https://github.com/Rullst/Rullst/commit/527e2e054925d4b739c674ee59bde7459baa29d8"
        },
        "date": 1797619315555,
        "tool": "cargo",
        "benches": [
          {
            "name": "reference/fnv_table_1mib",
            "value": 1008107,
            "range": "± 1869",
            "unit": "ns/iter"
          },
          {
            "name": "reference/ascii_lowercase_1mib",
            "value": 38436,
            "range": "± 1774",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.0",
            "value": 2464,
            "range": "± 154",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/13.1",
            "value": 3081,
            "range": "± 38",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body/benign_form_small/no_waf",
            "value": 1002,
            "range": "± 21",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.0",
            "value": 777342,
            "range": "± 4102",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_96kib/13.1",
            "value": 867179,
            "range": "± 55263",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.0",
            "value": 1810374,
            "range": "± 100671",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_96kib/13.1",
            "value": 5042770,
            "range": "± 225940",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.0",
            "value": 8190140,
            "range": "± 428355",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/benign_json_1mib/13.1",
            "value": 8545743,
            "range": "± 22370",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.0",
            "value": 18455220,
            "range": "± 89057",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib/13.1",
            "value": 52653101,
            "range": "± 225284",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.0",
            "value": 19417478,
            "range": "± 66244",
            "unit": "ns/iter"
          },
          {
            "name": "waf_body_large/crafted_text_1mib_s/13.1",
            "value": 55496749,
            "range": "± 2646712",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.0",
            "value": 73275492,
            "range": "± 951610",
            "unit": "ns/iter"
          },
          {
            "name": "waf_concurrent/8x_crafted_text_1mib/13.1",
            "value": 208387680,
            "range": "± 16064369",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/generate_csrf_token",
            "value": 94,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "csrf/mask_csrf_token",
            "value": 88,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/generate",
            "value": 36,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csp_nonce/get_or_insert_and_read",
            "value": 99,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "reference/rng_base64_64b",
            "value": 59,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_mint",
            "value": 1313,
            "range": "± 62",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/text_cookie",
            "value": 1221,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "csrf_middleware/post_verify",
            "value": 1481,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/no_layers",
            "value": 469,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.0",
            "value": 2502,
            "range": "± 144",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_mint/13.1",
            "value": 2000,
            "range": "± 49",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/no_layers",
            "value": 523,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.0",
            "value": 3217,
            "range": "± 298",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/text_cookie/13.1",
            "value": 2355,
            "range": "± 108",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/no_layers",
            "value": 538,
            "range": "± 25",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.0",
            "value": 2931,
            "range": "± 18",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/html_cookie/13.1",
            "value": 2441,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/no_layers",
            "value": 614,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.0",
            "value": 3059,
            "range": "± 13",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/post_verify/13.1",
            "value": 2553,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/no_layers",
            "value": 889,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.0",
            "value": 4990,
            "range": "± 148",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_get/13.1",
            "value": 4584,
            "range": "± 36",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/no_layers",
            "value": 1116,
            "range": "± 31",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.0",
            "value": 6953,
            "range": "± 458",
            "unit": "ns/iter"
          },
          {
            "name": "security_stack/browser_form/13.1",
            "value": 7396,
            "range": "± 58",
            "unit": "ns/iter"
          }
        ]
      }
    ]
  }
}