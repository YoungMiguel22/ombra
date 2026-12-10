"""Crea el latest.json de las actualizaciones automáticas a partir de las firmas.

Uso: python3 scripts/latest-json.py CARPETA_FIRMAS DUEÑO/REPO vX.Y.Z SALIDA
Si no hay firmas (se compiló sin la clave), no crea nada.
"""

import datetime
import json
import pathlib
import sys

firmas, repo, etiqueta, salida = pathlib.Path(sys.argv[1]), sys.argv[2], sys.argv[3], pathlib.Path(sys.argv[4])

# archivo de la descarga -> plataforma, como la llama el actualizador de Tauri
PLATAFORMAS = {
    "-Windows-Instalador.exe": "windows-x86_64",
    "-Linux-Portable.AppImage": "linux-x86_64",
    "-Mac-AppleSilicon.app.tar.gz": "darwin-aarch64",
    "-Mac-Intel.app.tar.gz": "darwin-x86_64",
}

plataformas = {}
for sig in sorted(firmas.glob("*.sig")) if firmas.is_dir() else []:
    archivo = sig.name[: -len(".sig")]
    for fin, plataforma in PLATAFORMAS.items():
        if archivo.endswith(fin):
            plataformas[plataforma] = {
                "signature": sig.read_text().strip(),
                "url": f"https://github.com/{repo}/releases/download/{etiqueta}/{archivo}",
            }

if not plataformas:
    print("Sin firmas: no hay actualizaciones automáticas en esta versión")
    sys.exit(0)

salida.write_text(
    json.dumps(
        {
            "version": etiqueta.lstrip("v"),
            "notes": f"https://github.com/{repo}/releases/tag/{etiqueta}",
            "pub_date": datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="seconds"),
            "platforms": plataformas,
        },
        indent=2,
    )
    + "\n"
)
print(f"latest.json: {', '.join(sorted(plataformas))}")
