"""Rassemble les licences des bibliothèques liées dans 36musicpc.exe.

    python outils/licences.py        (écrit LICENCES-TIERCES.txt ; rien n'est téléchargé)
"""

import collections
import json
import pathlib
import re
import subprocess

RACINE = pathlib.Path(__file__).resolve().parent.parent
CIBLE = "x86_64-pc-windows-msvc"
NOMS = re.compile(r"^(licen[cs]e|copying|copyright|notice|unlicense|ofl|ufl)", re.I)


def cargo(*args):
    return subprocess.run(["cargo", *args], cwd=RACINE, capture_output=True, check=True).stdout.decode("utf-8")


def textes(dossier):
    """Textes de licence d'un crate, y compris ceux du code C ou des polices qu'il embarque."""
    for f in sorted(dossier.rglob("*")):
        profond = len(f.relative_to(dossier).parts)
        if f.is_file() and profond <= 4 and (NOMS.match(f.name) or (f.parent.name == "fonts" and f.suffix == ".txt")) and f.stat().st_size < 60_000 and f.suffix.lower() in ("", ".txt", ".md", ".mit", ".apache"):
            t = f.read_text(encoding="utf-8", errors="replace").replace("\r\n", "\n").strip()
            if len(t) > 100:
                yield re.sub(r"[ \t]+\n", "\n", t)


liés = set()
for ligne in cargo("tree", "-e", "normal", "--target", CIBLE, "--prefix", "none", "-f", "{p}").splitlines():
    m = re.match(r"(\S+) v(\S+)", ligne)
    if m:
        liés.add(m.groups())

crates = [p for p in json.loads(cargo("metadata", "--format-version", "1", "--filter-platform", CIBLE))["packages"]
          if (p["name"], p["version"]) in liés and p["source"]]
crates.sort(key=lambda p: (p["name"], p["version"]))

par_texte = collections.OrderedDict()
for p in crates:
    for t in textes(pathlib.Path(p["manifest_path"]).parent):
        # Un même texte, aux espaces près, n'est écrit qu'une fois.
        clé = re.sub(r"\s+", " ", t)
        par_texte.setdefault(clé, (t, []))[1].append(f"{p['name']} {p['version']}")

out = [
    "36MusicPC : bibliothèques tierces et leurs licences",
    "",
    "L'exécutable contient les bibliothèques ci-dessous, non modifiées. Leur code source est",
    "disponible à l'adresse https://crates.io/crates/<nom>/<version>, y compris celui des",
    "bibliothèques sous licence MPL-2.0 (symphonia, nucleo-matcher). Fichier produit par outils/licences.py.",
    "",
]
out += [f"  {p['name']} {p['version']} : {p['license'] or 'voir le texte'}" for p in crates]
for t, noms in par_texte.values():
    noms = sorted(set(noms))
    out += ["", "=" * 90, "Pour : " + ", ".join(noms), "=" * 90, "", t]
(RACINE / "LICENCES-TIERCES.txt").write_text("\n".join(out) + "\n", encoding="utf-8", newline="\n")
print(f"{len(crates)} bibliothèques, {len(par_texte)} textes")
