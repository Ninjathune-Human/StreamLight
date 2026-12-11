# Bande son de l'alerte de sub : effets chiptune et « pops », calés sur la chronologie de la page de l'animation.
# Entièrement synthétisée, aucun échantillon. Usage : python3 son.py sortie.wav (numpy requis).
import numpy as np, wave, sys
SR = 48000
T = dict(mur=.40, balle=.45, choc=.85, merci=1.55, saut=4.40, prise=4.80, casse=5.25, impact=5.61, envol=5.75, clair=6.02, fin=6.90)
N = int(T['fin'] * SR); mix = np.zeros(N + SR)
rng = np.random.default_rng(7)
def env(n, a=.002, d=None, r=.01):
    e = np.ones(n); na = max(1, int(a * SR)); e[:na] = np.linspace(0, 1, na)
    if d: e *= np.exp(-np.arange(n) / (d * SR))
    nr = min(n, max(1, int(r * SR))); e[-nr:] *= np.linspace(1, 0, nr); return e
def phase(f, n):
    f = np.broadcast_to(np.asarray(f, float), (n,)); return np.cumsum(f) / SR
def carre(f, dur, duty=.5):
    n = int(dur * SR); p = phase(f, n) % 1; return np.where(p < duty, 1.0, -1.0)
def tri(f, dur):
    n = int(dur * SR); p = phase(f, n) % 1; return 4 * np.abs(p - .5) - 1
def sinus(f, dur):
    n = int(dur * SR); return np.sin(2 * np.pi * phase(f, n))
def bruit(dur, f0, f1=None):
    n = int(dur * SR); f = np.geomspace(f0, f1 or f0, n); pas = np.floor(np.cumsum(f) / SR).astype(int)
    return rng.uniform(-1, 1, pas[-1] + 2)[pas]
def glisse(f0, f1, dur): return np.geomspace(f0, f1, int(dur * SR))
def pose(t, s, vol=1.0):
    i = int(t * SR); mix[i:i + len(s)] += s[:len(mix) - i] * vol
def pop(t, f0, dur=.09, vol=.5, chute=.45):
    n = int(dur * SR); pose(t, sinus(glisse(f0, f0 * chute, dur), dur) * env(n, .001, dur / 3), vol)
def note(t, f, dur, vol=.2, duty=.25, vib=0):
    n = int(dur * SR); ff = f * (1 + vib * np.sin(2 * np.pi * 6.5 * np.arange(n) / SR) * np.linspace(0, 1, n)); pose(t, carre(ff, dur, duty) * env(n, .003, None, .03), vol)
def basse(t, f, dur, vol=.3): n = int(dur * SR); pose(t, tri(f, dur) * env(n, .004, None, .03), vol)
M = lambda m: 440 * 2 ** ((m - 69) / 12)

# 1. Le mur s'empile : huit pops qui montent.
for i in range(8): pop(.05 + i * .045, 420 + i * 70, .07, .42)
# 2. La balle : sifflement montant.
n = int(.40 * SR); pose(T['balle'], carre(glisse(280, 1500, .40), .40, .25) * env(n, .01, None, .02) * np.linspace(.3, 1, n), .16)
# 3. Le choc : explosion, coup sourd, éclat.
n = int(.45 * SR); pose(T['choc'], bruit(.45, 9000, 700) * env(n, .001, .13), .55)
n = int(.30 * SR); pose(T['choc'], sinus(glisse(150, 38, .30), .30) * env(n, .001, .10), .8)
pop(T['choc'], 1800, .12, .35, .3)
# 4. Les éclats se rangent : arpège montant, puis fanfare.
for i, m in enumerate([72, 76, 79, 84, 88, 91, 96]): note(.93 + i * .078, M(m), .075, .15, .125)
d = .094   # double croche à 160 à la noire
fan = [(0, 84, 2), (2, 84, 1), (3, 84, 1), (4, 88, 2), (6, 91, 2), (8, 88, 1), (9, 91, 1), (10, 96, 7)]
for p, m, l in fan:
    note(T['merci'] + p * d, M(m), l * d * .92, .2, .25, .012 if l > 4 else 0)
    note(T['merci'] + p * d, M(m - (5 if m in (84, 96) else 4)), l * d * .92, .09, .5)
for p, m, l in [(0, 48, 4), (4, 52, 2), (6, 55, 2), (8, 55, 2), (10, 48, 7)]: basse(T['merci'] + p * d, M(m), l * d * .9, .34)
for p in (0, 2, 3, 4, 6, 8, 9, 10): n = int(.05 * SR); pose(T['merci'] + p * d, bruit(.05, 11000) * env(n, .001, .012), .14)
# 5. Les lettres sautillent : petits pings d'étincelles.
for i in range(9): pop(3.25 + i * .14 + rng.uniform(0, .03), M([96, 100, 103, 108, 103, 100, 96, 103, 108][i]), .11, .09, .98)
# 6. Le héros saute : « boing » montant, puis il agrippe.
n = int(.34 * SR); pose(T['saut'], carre(glisse(220, 990, .34), .34, .5) * env(n, .004, None, .04), .2)
pop(T['prise'], 700, .06, .5, .5); pop(T['prise'] + .03, 300, .08, .4, .6)
# 7. Le titre grince sous le poids.
dur = T['casse'] - T['prise'] - .12; n = int(dur * SR); x = np.arange(n) / SR
f = np.linspace(128, 96, n) * (1 + .05 * np.sin(2 * np.pi * 11 * x)); pose(T['prise'] + .12, carre(f, dur, .2) * (.55 + .45 * np.sign(np.sin(2 * np.pi * 21 * x))) * env(n, .02, None, .02), .16)
# 8. Ça casse : craquement, puis sifflet de chute.
n = int(.05 * SR); pose(T['casse'], bruit(.05, 14000, 3000) * env(n, .001, .012), .6); pop(T['casse'], 900, .05, .5, .3)
dur = T['impact'] - T['casse']; n = int(dur * SR); x = np.arange(n) / SR
pose(T['casse'] + .02, sinus(glisse(1700, 260, dur) * (1 + .03 * np.sin(2 * np.pi * 14 * x)), dur) * env(n, .01, None, .02), .3)
# 9. L'écrasement : gros « pouf ».
n = int(.60 * SR); pose(T['impact'], bruit(.60, 5000, 300) * env(n, .001, .17), .7)
n = int(.40 * SR); pose(T['impact'], sinus(glisse(110, 30, .40), .40) * env(n, .001, .14), .95)
for i in range(5): pop(T['impact'] + .03 + i * .035, 260 + rng.uniform(0, 240), .09, .3, .5)
# 10. Le héros est éjecté : ressort, puis descente sonnée.
n = int(.16 * SR); pose(T['envol'], sinus(glisse(260, 1150, .16), .16) * env(n, .003, None, .02), .32)
dur = .82; n = int(dur * SR); x = np.arange(n) / SR
pose(T['envol'] + .16, tri(glisse(1150, 150, dur) * (1 + .09 * np.sin(2 * np.pi * 8.5 * x)), dur) * env(n, .005, None, .06) * np.linspace(1, .55, n), .3)
for i in range(4): pop(T['envol'] + .25 + i * .15, M(100 - i * 3), .07, .08, .98)
# 11. Point final : deux pops.
pop(6.66, 520, .08, .45); pop(6.78, 330, .1, .5)

mix = mix[:N]; mix = np.tanh(mix * 1.15); mix *= .84 / np.max(np.abs(mix))
fin = int(.03 * SR); mix[-fin:] *= np.linspace(1, 0, fin)
pcm = (np.stack([mix, mix], 1) * 32767).astype('<i2')
with wave.open(sys.argv[1] if len(sys.argv) > 1 else 'son.wav', 'wb') as w: w.setnchannels(2); w.setsampwidth(2); w.setframerate(SR); w.writeframes(pcm.tobytes())
rms = [float(np.sqrt(np.mean(mix[int(a * SR):int(b * SR)] ** 2))) for a, b in [(0, .85), (.85, 1.55), (1.55, 3.2), (3.2, 4.4), (4.4, 5.25), (5.25, 5.61), (5.61, 6.9)]]
print('durée', len(mix) / SR, 'niveaux', [round(v, 3) for v in rms])
