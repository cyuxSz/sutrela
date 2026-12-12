"""Alinea las fases que marca cada app con las muestras de memoria y escribe un resumen.

Para cada fase toma la mediana de las muestras de los 2 s anteriores a la marca
(las apps marcan la fase al final de un reposo de 6 s).
"""
import csv
import json
import statistics
import sys
from pathlib import Path

d = Path(sys.argv[1])
resumen = {}
for nombre in sys.argv[2:]:
    inicio = int((d / f"inicio-{nombre}.txt").read_text(encoding="utf-8-sig").strip())
    muestras = []
    with open(d / f"memoria-{nombre}.csv", encoding="utf-8-sig") as f:
        for fila in csv.DictReader(f):
            muestras.append((int(fila["t_ms"]), float(fila["working_set_mb"]), float(fila["privada_mb"]), int(fila["procesos"])))
    fases = {}
    with open(d / f"fases-{nombre}.csv", encoding="utf-8-sig") as f:
        for linea in f:
            t, fase = linea.strip().split(",", 1)
            t = int(t)
            if fase == "cargado":
                fases[fase] = {"ms_desde_lanzar": t - inicio}
                continue
            ventana = [m for m in muestras if t - 2000 <= m[0] <= t]
            if not ventana:
                continue
            fases[fase] = {
                "working_set_mb": round(statistics.median(m[1] for m in ventana), 1),
                "privada_mb": round(statistics.median(m[2] for m in ventana), 1),
                "procesos": max(m[3] for m in ventana),
            }
    pico = max(muestras, key=lambda m: m[2]) if muestras else None
    fases["pico_privada_mb"] = round(pico[2], 1) if pico else None
    res = d / f"resultados-{nombre}.json"
    if res.exists():
        datos = json.loads(res.read_text(encoding="utf-8"))
        datos.pop("mermaid_svg", None)
        fases["app"] = datos
    resumen[nombre] = fases

(d / "resumen.json").write_text(json.dumps(resumen, indent=2, ensure_ascii=False), encoding="utf-8")
print(json.dumps(resumen, indent=2, ensure_ascii=False))
