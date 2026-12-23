"""Fabrique crates/retro-app/icone/retro-eq.ico d'après le composant `Logo`.

À relancer seulement si le logo change : python3 scripts/icone.py (demande Pillow).
Les nombres sont ceux de ui/composants.slint, sur une grille de 64.
"""

from pathlib import Path

from PIL import Image, ImageDraw

FOND, AMBRE, ROUILLE, SARCELLE = "#1B1E22", "#F3A712", "#C4461F", "#2AB7A9"
TAILLES = [16, 20, 24, 32, 40, 48, 64, 128, 256]
E = 16  # points par unité de la grille : on dessine en grand, puis on réduit


def logo():
    cote = 64 * E
    dessin = Image.new("RGBA", (cote, cote), FOND)
    d = ImageDraw.Draw(dessin)
    for x, y, couleur in [
        (10.4, 38, SARCELLE),
        (19.6, 20, ROUILLE),
        (28.8, 45, SARCELLE),
        (38, 27, SARCELLE),
        (47.2, 36, SARCELLE),
    ]:
        d.rounded_rectangle([x * E, y * E, (x + 6.4) * E, (y + 64) * E], 3.2 * E, couleur)
    for y in (44, 50, 55.5):
        d.rectangle([0, y * E, cote, (y + 2) * E], FOND)
    d.ellipse([0, 0, cote - 1, cote - 1], outline=AMBRE, width=4 * E)
    rond = Image.new("L", (cote, cote), 0)
    ImageDraw.Draw(rond).ellipse([0, 0, cote - 1, cote - 1], fill=255)
    dessin.putalpha(rond)
    return dessin


if __name__ == "__main__":
    sortie = Path(__file__).parent.parent / "crates/retro-app/icone/retro-eq.ico"
    grand = logo()
    images = [grand.resize((t, t), Image.LANCZOS) for t in TAILLES]
    images[-1].save(sortie, sizes=[(t, t) for t in TAILLES], append_images=images[:-1])
