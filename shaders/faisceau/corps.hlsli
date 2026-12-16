// Corps de dessin du theme Faisceau. Ecrit UNE fois : inclus par l'effet libobs (faisceau.effect, langage proche
// du HLSL) et par la page WebGL d'outillage (tools/shaders/), qui definit quelques equivalents (float2 pour vec2,
// lerp pour mix, frac pour fract, atan2 pour atan, saturate).
//
// Regles d'ecriture pour rester valable des deux cotes : litteraux toujours flottants (1.0, jamais 1), pas de
// tableaux, pas de constructeurs a un seul scalaire, pas d'operateur ternaire sur des vecteurs, pas de mot
// reserve de l'un des deux langages.
//
// Tout est une fonction du temps et des entrees : aucune valeur aleatoire par image. Le repere est celui de
// l'image, origine en haut a gauche, unite = hauteur de l'image (la largeur vaut `asp`).
//
// Cout : aucune boucle de pixels couteuse : un ruban est une suite d'au plus 10 segments (droites et arcs de
// cercle) dont la distance est calculee en forme fermee, sans bruit ni marche de rayons.

// Entrees communes : res (taille en pixels), mode (0 demarrage, 1 pause, 2 fin, 3 volet de transition),
// phase (secondes d'animation), tighten (0 a 1), sweep (-1 ou 0 a 1), progress (-1 ou 0 a 1).

float fz_pi() { return 3.14159265; }

float fz_ease(float x)
{
    float t = saturate(x);
    return t * t * (3.0 - 2.0 * t);
}

float fz_hash(float2 q)
{
    return frac(sin(dot(q, float2(12.9898, 78.233))) * 43758.5453);
}

float3 fz_fond() { return float3(0.0510, 0.0549, 0.0706); }
float3 fz_creme() { return float3(0.949, 0.937, 0.914); }

float3 fz_bande(float i)
{
    if (i < 0.5) { return float3(0.902, 0.224, 0.275); }
    if (i < 1.5) { return float3(0.969, 0.498, 0.0); }
    if (i < 2.5) { return float3(0.988, 0.749, 0.286); }
    return float3(0.0, 0.706, 0.847);
}

// Couleur de la bande qui contient t4 (position en bandes, de 0 a 4), fondu d'un pixel aux jointures.
float3 fz_bandes(float t4, float aa)
{
    float c = clamp(t4, 0.0, 3.999);
    float i = floor(c);
    float f = c - i;
    float3 col = fz_bande(i);
    if (i > 0.5) { col = lerp(fz_bande(i - 1.0), col, saturate(f / aa * 0.5 + 0.5)); }
    if (i < 2.5) { col = lerp(col, fz_bande(i + 1.0), saturate((f - 1.0) / aa * 0.5 + 0.5)); }
    return col;
}

// Chemin du ruban : depart (x, y, cap) puis au plus 10 segments (longueur, courbure signee ; 0 de longueur = inutilise).
float3 fz_depart(float mode, float asp)
{
    if (mode < 0.5) { return float3(-0.35, 0.90, 0.0); }
    if (mode < 1.5) { return float3(0.22, 0.72, 0.0); }
    return float3(-0.35, 0.93, 0.0);
}

float2 fz_seg(float mode, float i, float asp)
{
    float pi = fz_pi();
    float q = pi * 0.5;
    if (mode < 0.5)
    {
        // Demarrage : voie du bas, montee a droite, boucle, sortie par le haut vers la droite.
        if (i < 0.5) { return float2(asp * 0.62 + 0.35, 0.0); }
        if (i < 1.5) { return float2(0.22 * q, -1.0 / 0.22); }
        if (i < 2.5) { return float2(0.12, 0.0); }
        if (i < 3.5) { return float2(0.17 * 2.0 * pi, 1.0 / 0.17); }
        if (i < 4.5) { return float2(0.20, 0.0); }
        if (i < 5.5) { return float2(0.20 * q, 1.0 / 0.20); }
        if (i < 6.5) { return float2(asp - 0.60 + 0.5, 0.0); }
        return float2(0.0, 0.0);
    }
    if (mode < 1.5)
    {
        // Pause : un stade (deux droites, deux demi-cercles), parcouru en continu.
        if (i < 0.5) { return float2(asp - 0.44, 0.0); }
        if (i < 1.5) { return float2(0.10 * pi, 1.0 / 0.10); }
        if (i < 2.5) { return float2(asp - 0.44, 0.0); }
        if (i < 3.5) { return float2(0.10 * pi, 1.0 / 0.10); }
        return float2(0.0, 0.0);
    }
    // Fin : le ruban longe le cadre de l'ecran par le bas, la droite, le haut et la gauche, puis se denoue.
    if (i < 0.5) { return float2(asp - 0.21 + 0.35, 0.0); }
    if (i < 1.5) { return float2(0.14 * q, -1.0 / 0.14); }
    if (i < 2.5) { return float2(0.58, 0.0); }
    if (i < 3.5) { return float2(0.14 * q, -1.0 / 0.14); }
    if (i < 4.5) { return float2(asp - 0.42, 0.0); }
    if (i < 5.5) { return float2(0.14 * q, -1.0 / 0.14); }
    if (i < 6.5) { return float2(0.40, 0.0); }
    if (i < 7.5) { return float2(0.20 * q, 1.0 / 0.20); }
    if (i < 8.5) { return float2(0.5, 0.0); }
    return float2(0.0, 0.0);
}

float fz_longueur_ruban(float mode, float asp)
{
    if (mode < 0.5) { return 1.5; }
    if (mode < 1.5) { return 1.2; }
    return 1.7;
}

float fz_periode(float mode)
{
    if (mode < 0.5) { return 24.0; }
    if (mode < 1.5) { return 30.0; }
    return 15.0;
}

float fz_longueur_chemin(float mode, float asp)
{
    float total = 0.0;
    for (int i = 0; i < 10; i++) { total += fz_seg(mode, float(i), asp).x; }
    return total;
}

// Ruban : rgb et couverture (anticrenelage d'un pixel, `px`) au point p. Les deux couches du dessus se melent
// (croisement de la boucle : la tete passe sur la queue).
float4 fz_ruban(float2 p, float px, float mode, float phase, float bw, float asp)
{
    float hw = bw * 2.0;
    float lr = fz_longueur_ruban(mode, asp);
    float ptot = fz_longueur_chemin(mode, asp);
    float closed = 0.0;
    float head = 0.0;
    float u = frac(phase / fz_periode(mode));
    if (mode < 1.5 && mode > 0.5)
    {
        closed = 1.0;
        head = u * ptot;
    }
    else
    {
        head = u * (ptot + lr);
    }
    float3 d0 = fz_depart(mode, asp);
    float2 pos = float2(d0.x, d0.y);
    float th = d0.z;
    float s0 = 0.0;
    float relA = -1.0e9;
    float4 cA = float4(0.0, 0.0, 0.0, 0.0);
    float relB = -1.0e9;
    float4 cB = float4(0.0, 0.0, 0.0, 0.0);
    for (int i = 0; i < 10; i++)
    {
        float2 sg = fz_seg(mode, float(i), asp);
        float len = sg.x;
        float k = sg.y;
        if (len > 0.0)
        {
            float2 d = float2(cos(th), sin(th));
            float2 n = float2(-d.y, d.x);
            float2 v = p - pos;
            float s = 0.0;
            float off = 0.0;
            float2 fin = pos;
            if (abs(k) < 0.0001)
            {
                s = dot(v, d);
                off = dot(v, n);
                fin = pos + d * len;
            }
            else
            {
                float r = 1.0 / k;
                float sgn = sign(k);
                float2 c = pos + n * r;
                float2 w = p - c;
                float alpha = atan2(sgn * w.x, -sgn * w.y);
                float dl = (alpha - th) * sgn;
                dl = dl - 6.2831853 * floor(dl / 6.2831853);
                s = dl / abs(k);
                off = sgn * (abs(r) - length(w));
                float th2 = th + k * len;
                fin = c + r * float2(sin(th2), -cos(th2));
            }
            if (s >= 0.0 && s <= len)
            {
                float rel = s0 + s - head;
                if (closed > 0.5) { rel = rel - ptot * ceil(rel / ptot); }
                float cov = saturate(0.5 + (hw - abs(off)) / px) * saturate(0.5 + (rel + lr) / px) * saturate(0.5 - rel / px);
                if (cov > 0.002)
                {
                    float4 cand = float4(fz_bandes((off + hw) / bw, px / bw), cov);
                    if (rel > relA)
                    {
                        relB = relA;
                        cB = cA;
                        relA = rel;
                        cA = cand;
                    }
                    else if (rel > relB)
                    {
                        relB = rel;
                        cB = cand;
                    }
                }
            }
            pos = fin;
            th = th + k * len;
            s0 = s0 + len;
        }
    }
    float a = cA.w + cB.w * (1.0 - cA.w);
    float3 rgb = float3(0.0, 0.0, 0.0);
    if (a > 0.0001) { rgb = (cA.xyz * cA.w + cB.xyz * cB.w * (1.0 - cA.w)) / a; }
    return float4(rgb, a);
}

// Mur de quatre bandes qui traverse l'ecran en biais (balayage du zero du compte a rebours).
float4 fz_balayage(float2 p, float px, float prog, float asp)
{
    float2 m = float2(0.9511, 0.3090);
    float q = dot(p, m);
    float qmax = asp * m.x + m.y;
    float epais = 0.60;
    float tete = lerp(-0.05, qmax + epais + 0.05, fz_ease(prog));
    float rel = q - (tete - epais);
    float cov = saturate(0.5 + rel / px) * saturate(0.5 + (epais - rel) / px);
    return float4(fz_bandes(rel / epais * 4.0, px * 4.0 / epais), cov);
}

float4 fz_rect(float2 p, float2 a, float2 b, float px)
{
    float2 c = (a + b) * 0.5;
    float2 h = (b - a) * 0.5;
    float2 q = abs(p - c) - h;
    float dd = max(q.x, q.y);
    return float4(0.0, 0.0, 0.0, saturate(0.5 - dd / px));
}

float3 fz_sur(float3 dest, float3 col, float cov)
{
    return lerp(dest, col, saturate(cov));
}

// Ecran d'attente complet (opaque).
float4 fz_ecran(float2 uv, float2 res, float mode, float phase, float tighten, float sweep)
{
    float asp = res.x / res.y;
    float2 p = float2(uv.x * asp, uv.y);
    float px = 1.0 / res.y;
    float3 col = fz_fond();

    // Grille fine, maille de 64 pixels a 1080p.
    float cell = 64.0 / 1080.0;
    float2 g = abs(frac(p / cell + 0.5) - 0.5) * cell;
    float gl = 1.0 - saturate(min(g.x, g.y) / px);
    col = fz_sur(col, fz_creme(), gl * 0.045);

    // Ruban.
    float bw = 0.025 * lerp(1.0, 0.55, saturate(tighten));
    float4 r = fz_ruban(p, px, mode, phase, bw, asp);
    col = fz_sur(col, r.xyz, r.w);

    // Cadre du compte a rebours (ecran de demarrage), a l'emplacement par defaut du calque Compte a rebours.
    if (mode < 0.5)
    {
        float2 a = float2(0.30 * asp, 0.42) - 0.014;
        float2 b = float2(0.70 * asp, 0.58) + 0.014;
        float4 pan = fz_rect(p, a, b, px);
        col = fz_sur(col, fz_fond(), pan.w * 0.78);
        float4 dedans = fz_rect(p, a + 0.003, b - 0.003, px);
        col = fz_sur(col, fz_creme(), (pan.w - dedans.w) * 0.55);
        // Pastille de quatre couleurs sur le bord haut gauche.
        float bx = (p.x - a.x - 0.02) / 0.016;
        float by = p.y - a.y;
        if (bx >= 0.0 && bx < 4.0 && by > -0.012 && by < 0.012)
        {
            col = fz_bande(floor(bx));
        }
    }

    // Soulignement de quatre couleurs sous la zone de titre.
    float ux = (uv.x - 0.30) / 0.40;
    if (ux >= 0.0 && ux < 1.0 && abs(uv.y - 0.298) < 0.005)
    {
        col = fz_bande(floor(ux * 4.0));
    }

    // Cadres d'angle, facon viseur.
    float2 qd = float2(min(p.x, asp - p.x), min(p.y, 1.0 - p.y));
    float inset = 0.035;
    float arm = 0.06;
    float th = 0.0032;
    float bx1 = saturate(0.5 + (th * 0.5 - abs(qd.x - inset)) / px) * saturate(0.5 + (arm + inset - qd.y) / px) * saturate(0.5 + (qd.y - inset + th * 0.5) / px);
    float by1 = saturate(0.5 + (th * 0.5 - abs(qd.y - inset)) / px) * saturate(0.5 + (arm + inset - qd.x) / px) * saturate(0.5 + (qd.x - inset + th * 0.5) / px);
    col = fz_sur(col, fz_creme(), max(bx1, by1) * 0.6);

    // Balayage du zero.
    if (sweep >= 0.0)
    {
        float4 sw = fz_balayage(p, px, sweep, asp);
        col = fz_sur(col, sw.xyz, sw.w);
    }

    // Finitions : lignes de balayage, vignette, grain fixe.
    float row = floor(uv.y * res.y);
    float ln = floor(row - 3.0 * floor(row / 3.0));
    if (ln < 1.0) { col = col * 0.93; }
    float2 vc = (uv - 0.5) * float2(1.0, 0.85);
    float vg = smoothstep(0.30, 0.78, length(vc));
    col = col * (1.0 - 0.55 * vg);
    float gr = fz_hash(floor(uv * res)) - 0.5;
    col = col + gr * 0.024;
    return float4(saturate(col), 1.0);
}

// Volet de transition : quatre couleurs en bandes larges et inclinees qui couvrent l'image a 47,5 % de la duree
// (570 ms sur 1200 ms), la gardent entierement couverte de 40 % a 55 %, puis se retirent dans le meme sens.
float4 fz_volet(float2 uv, float2 res, float progress)
{
    if (progress < 0.0) { return float4(0.0, 0.0, 0.0, 0.0); }
    float asp = res.x / res.y;
    float2 p = float2(uv.x * asp, uv.y);
    float px = 1.0 / res.y;
    float2 m = float2(0.9511, 0.3090);
    float2 nn = float2(-0.3090, 0.9511);
    float q = dot(p, m);
    float o = dot(p, nn);
    float qmax = asp * m.x + m.y;
    float larg = 0.19;
    float omin = -asp * m.y;
    float jf = (o - omin) / larg;
    float j0 = floor(jf);
    float fj = jf - j0;
    // Bande voisine la plus proche (pour fondre la jointure entre deux bandes).
    float jn = j0 - 1.0;
    float wn = saturate(0.5 - fj * larg / px * 0.5);
    if (fj > 0.5)
    {
        jn = j0 + 1.0;
        wn = saturate(0.5 - (1.0 - fj) * larg / px * 0.5);
    }
    float4 ca = float4(0.0, 0.0, 0.0, 0.0);
    float4 cb = float4(0.0, 0.0, 0.0, 0.0);
    for (int n = 0; n < 2; n++)
    {
        float j = j0;
        if (n > 0) { j = jn; }
        float dly = frac(j * 0.381966) * 0.10;
        float ent = fz_ease((progress - dly) / 0.30);
        float sor = fz_ease((progress - 0.55 - dly) / 0.35);
        float e1 = lerp(-0.06, qmax + 0.06, ent);
        float e2 = lerp(-0.06, qmax + 0.06, sor);
        float cov = saturate(0.5 + (e1 - q) / px) * saturate(0.5 + (q - e2) / px);
        float4 c = float4(fz_bande(j - 4.0 * floor(j / 4.0)), cov);
        if (n > 0) { cb = c; } else { ca = c; }
    }
    float aw = ca.w * (1.0 - wn) + cb.w * wn;
    float3 rgb = fz_bande(0.0);
    if (aw > 0.0001) { rgb = (ca.xyz * ca.w * (1.0 - wn) + cb.xyz * cb.w * wn) / aw; }
    return float4(rgb, aw);
}
