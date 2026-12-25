.pragma library
// Desenhos do Lucide (https://lucide.dev), licença ISC.
var desenhos = {
    "languages": "<path d='m5 8 6 6' /><path d='m4 14 6-6 2-3' /><path d='M2 5h12' /><path d='M7 2h1' /><path d='m22 22-5-10-5 10' /><path d='M14 18h6' />",
    "wifi": "<path d='M12 20h.01' /><path d='M2 8.82a15 15 0 0 1 20 0' /><path d='M5 12.859a10 10 0 0 1 14 0' /><path d='M8.5 16.429a5 5 0 0 1 7 0' />",
    "wifi-off": "<path d='M12 20h.01' /><path d='M8.5 16.429a5 5 0 0 1 7 0' /><path d='M5 12.859a10 10 0 0 1 5.17-2.69' /><path d='M19 12.859a10 10 0 0 0-2.007-1.523' /><path d='M2 8.82a15 15 0 0 1 4.177-2.643' /><path d='M22 8.82a15 15 0 0 0-11.288-3.764' /><path d='m2 2 20 20' />",
    "layout-grid": "<rect width='7' height='7' x='3' y='3' rx='1' /><rect width='7' height='7' x='14' y='3' rx='1' /><rect width='7' height='7' x='14' y='14' rx='1' /><rect width='7' height='7' x='3' y='14' rx='1' />",
    "hard-drive": "<path d='M10 16h.01' /><path d='M2.212 11.577a2 2 0 0 0-.212.896V18a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-5.527a2 2 0 0 0-.212-.896L18.55 5.11A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11z' /><path d='M21.946 12.013H2.054' /><path d='M6 16h.01' />",
    "user": "<path d='M19 21v-2a4 4 0 0 0-4-4H9a4 4 0 0 0-4 4v2' /><circle cx='12' cy='7' r='4' />",
    "list-checks": "<path d='M13 5h8' /><path d='M13 12h8' /><path d='M13 19h8' /><path d='m3 17 2 2 4-4' /><path d='m3 7 2 2 4-4' />",
    "check": "<path d='M20 6 9 17l-5-5' />",
    "x": "<path d='M18 6 6 18' /><path d='m6 6 12 12' />",
    "lock": "<rect width='18' height='11' x='3' y='11' rx='2' ry='2' /><path d='M7 11V7a5 5 0 0 1 10 0v4' />",
    "keyboard": "<path d='M10 8h.01' /><path d='M12 12h.01' /><path d='M14 8h.01' /><path d='M16 12h.01' /><path d='M18 8h.01' /><path d='M6 8h.01' /><path d='M7 16h10' /><path d='M8 12h.01' /><rect width='20' height='16' x='2' y='4' rx='2' />",
    "clock": "<circle cx='12' cy='12' r='10' /><path d='M12 6v6l4 2' />",
    "download": "<path d='M12 15V3' /><path d='M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4' /><path d='m7 10 5 5 5-5' />",
    "refresh-cw": "<path d='M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8' /><path d='M21 3v5h-5' /><path d='M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16' /><path d='M8 16H3v5' />",
    "triangle-alert": "<path d='m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3' /><path d='M12 9v4' /><path d='M12 17h.01' />",
    "info": "<circle cx='12' cy='12' r='10' /><path d='M12 16v-4' /><path d='M12 8h.01' />",
    "eye": "<path d='M2.062 12.348a1 1 0 0 1 0-.696 10.75 10.75 0 0 1 19.876 0 1 1 0 0 1 0 .696 10.75 10.75 0 0 1-19.876 0' /><circle cx='12' cy='12' r='3' />",
    "eye-off": "<path d='M10.733 5.076a10.744 10.744 0 0 1 11.205 6.575 1 1 0 0 1 0 .696 10.8 10.8 0 0 1-1.444 2.49' /><path d='M14.084 14.158a3 3 0 0 1-4.242-4.242' /><path d='M17.479 17.499a10.75 10.75 0 0 1-15.417-5.151 1 1 0 0 1 0-.696 10.75 10.75 0 0 1 4.446-5.143' /><path d='m2 2 20 20' />",
    "chevrons-up-down": "<path d='m7 15 5 5 5-5' /><path d='m7 9 5-5 5 5' />",
    "package": "<path d='M11 21.73a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73z' /><path d='M12 22V12' /><polyline points='3.29 7 12 12 20.71 7' /><path d='m7.5 4.27 9 5.15' />",
    "globe": "<circle cx='12' cy='12' r='10' /><path d='M12 2a14.5 14.5 0 0 0 0 20 14.5 14.5 0 0 0 0-20' /><path d='M2 12h20' />",
    "folder": "<path d='M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z' />",
    "archive": "<rect width='20' height='5' x='2' y='3' rx='1' /><path d='M4 8v11a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8' /><path d='M10 12h4' />",
    "image": "<rect width='18' height='18' x='3' y='3' rx='2' ry='2' /><circle cx='9' cy='9' r='2' /><path d='m21 15-3.086-3.086a2 2 0 0 0-2.828 0L6 21' />",
    "play": "<path d='M5 5a2 2 0 0 1 3.008-1.728l11.997 6.998a2 2 0 0 1 .003 3.458l-12 7A2 2 0 0 1 5 19z' />",
    "file-text": "<path d='M6 22a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h8a2.4 2.4 0 0 1 1.704.706l3.588 3.588A2.4 2.4 0 0 1 20 8v12a2 2 0 0 1-2 2z' /><path d='M14 2v5a1 1 0 0 0 1 1h5' /><path d='M10 9H8' /><path d='M16 13H8' /><path d='M16 17H8' />",
    "pencil-line": "<path d='M13 21h8' /><path d='m15 5 4 4' /><path d='M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497z' />",
    "calculator": "<rect width='16' height='20' x='4' y='2' rx='2' /><line x1='8' x2='16' y1='6' y2='6' /><line x1='16' x2='16' y1='14' y2='18' /><path d='M16 10h.01' /><path d='M12 10h.01' /><path d='M8 10h.01' /><path d='M12 14h.01' /><path d='M8 14h.01' /><path d='M12 18h.01' /><path d='M8 18h.01' />",
    "terminal": "<path d='M12 19h8' /><path d='m4 17 6-6-6-6' />",
    "shopping-bag": "<path d='M16 10a4 4 0 0 1-8 0' /><path d='M3.103 6.034h17.794' /><path d='M3.4 5.467a2 2 0 0 0-.4 1.2V20a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2V6.667a2 2 0 0 0-.4-1.2l-2-2.667A2 2 0 0 0 17 2H7a2 2 0 0 0-1.6.8z' />",
    "activity": "<path d='M22 12h-2.48a2 2 0 0 0-1.93 1.46l-2.35 8.36a.25.25 0 0 1-.48 0L9.24 2.18a.25.25 0 0 0-.48 0l-2.35 8.36A2 2 0 0 1 4.49 12H2' />",
    "circle-check": "<circle cx='12' cy='12' r='10' /><path d='m16 9-5.5 5.5L8 12' />",
    "rotate-cw": "<path d='M21 12a9 9 0 1 1-9-9c2.52 0 4.93 1 6.74 2.74L21 8' /><path d='M21 3v5h-5' />",
    "plus": "<path d='M5 12h14' /><path d='M12 5v14' />",
    "layout-dashboard": "<rect width='7' height='9' x='3' y='3' rx='1' /><rect width='7' height='5' x='14' y='3' rx='1' /><rect width='7' height='9' x='14' y='12' rx='1' /><rect width='7' height='5' x='3' y='16' rx='1' />",
    "monitor": "<rect width='20' height='14' x='2' y='3' rx='2' /><line x1='8' x2='16' y1='21' y2='21' /><line x1='12' x2='12' y1='17' y2='21' />",
    "signal": "<path d='M2 20h.01' /><path d='M7 20v-4' /><path d='M12 20v-8' /><path d='M17 20V8' /><path d='M22 4v16' />",
    "search": "<path d='m21 21-4.34-4.34' /><circle cx='11' cy='11' r='8' />",
    "cpu": "<path d='M12 20v2' /><path d='M12 2v2' /><path d='M17 20v2' /><path d='M17 2v2' /><path d='M2 12h2' /><path d='M2 17h2' /><path d='M2 7h2' /><path d='M20 12h2' /><path d='M20 17h2' /><path d='M20 7h2' /><path d='M7 20v2' /><path d='M7 2v2' /><rect x='4' y='4' width='16' height='16' rx='2' /><rect x='8' y='8' width='8' height='8' rx='1' />",
    "clapperboard": "<path d='m12.296 3.464 3.02 3.956' /><path d='M20.2 6 3 11l-.9-2.4c-.3-1.1.3-2.2 1.3-2.5l13.5-4c1.1-.3 2.2.3 2.5 1.3z' /><path d='M3 11h18v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z' /><path d='m6.18 5.276 3.1 3.899' />",
    "loader-circle": "<path d='M21 12a9 9 0 1 1-6.219-8.56' />"
}

function svg(nome, cor, grossura) {
    return "data:image/svg+xml;utf8," + encodeURIComponent("<svg xmlns='http://www.w3.org/2000/svg' width='96' height='96' viewBox='0 0 24 24' fill='none' stroke='" + cor
        + "' stroke-width='" + grossura + "' stroke-linecap='round' stroke-linejoin='round'>" + (desenhos[nome] || "") + "</svg>")
}
