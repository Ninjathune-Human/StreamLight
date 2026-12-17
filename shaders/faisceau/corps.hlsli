// Corps de dessin du theme Faisceau, version "compositions enchainees". Ecrit UNE fois : inclus par l'effet libobs
// (faisceau.effect, langage proche du HLSL) et par la page WebGL d'outillage (tools/shaders/), qui definit quelques
// equivalents (float2 pour vec2, lerp pour mix, frac pour fract, atan2 pour atan, saturate).
//
// Reference visuelle : tools/shaders/faisceau/reference/reference.html (canvas 2D) ; les valeurs ci-dessous (couleurs,
// largeurs, ecarts, temps, camera, fond, passages) en sont reprises. Le shader ne dessine aucun texte.
//
// Regles d'ecriture pour rester valable des deux cotes : litteraux toujours flottants (1.0, jamais 1), pas de
// tableaux, pas de constructeurs a un seul scalaire, pas d'operateur ternaire, aucun mot reserve de l'un des deux
// langages (long, smooth, pass, line, sample, half, shadow...). Fonctions simples, boucles marquees [loop], pas de
// deroulage geant (le lot v0.1.106 avait fait deborder la pile de D3DCompile).
//
// Tout est une fonction du temps et des entrees : aucune valeur aleatoire par image. Repere logique : 1920 x 1080
// (la hauteur de l'image vaut 1080 ; la largeur suit le canevas, centree).
//
// Cout : pour chaque pixel, la seule composition courante est calculee, avec quatre bandes ; chacune est une droite,
// un arc de cercle et une droite (tables ci-dessous, produites a partir de la reference), donc des distances en forme
// fermee. Aucune boucle sur des echantillons ; les grains de sable et la brume sont des motifs de cellules.
//
// Entrees communes : res (taille en pixels), mode (0 demarrage, 1 pause, 2 fin, 3 volet de transition Faisceau, 4
// transition de scene Rubans, 5 Vent de sable, 6 Eclat de soleil), phase (secondes d'animation, boucle de 30 s pour
// chaque ecran), tighten (inutilise : le compte a rebours ne serre plus les bandes), sweep (-1 ou 0 a 1 : balayage du
// zero), progress (-1 ou 0 a 1 : volet ou transition de scene), chain (enchainement entre compositions : 0 Rubans,
// 1 Vent de sable, 2 Eclat de soleil).

float fz_pi() { return 3.14159265; }

float fz_ease(float x)
{
    float t = saturate(x);
    return t * t * (3.0 - 2.0 * t);
}

float fz_eio(float x)
{
    float t = saturate(x);
    if (t < 0.5) { return 4.0 * t * t * t; }
    float u = -2.0 * t + 2.0;
    return 1.0 - u * u * u * 0.5;
}

float fz_ein(float x)
{
    float t = saturate(x);
    return t * t * t;
}

float fz_hash(float2 q)
{
    return frac(sin(dot(q, float2(12.9898, 78.233))) * 43758.5453);
}

// Couleurs des quatre bandes : cyan, vert, jaune, rouge (strictes, en aplat : ni filet ni ombre).
float3 fz_bande(float k)
{
    if (k < 0.5) { return float3(0.0, 0.7843, 1.0); }
    if (k < 1.5) { return float3(0.0941, 1.0, 0.2902); }
    if (k < 2.5) { return float3(1.0, 0.9020, 0.0); }
    return float3(1.0, 0.1216, 0.2275);
}
float3 fz_sable() { return float3(0.8706, 0.6980, 0.4706); }

// Chaque ecran boucle sur 30 s (la boucle de 240 s du moteur en est un multiple).
float fz_periode(float mode)
{
    return 30.0;
}

// ---------------------------------------------------------------------------------------------------------------
// Decor : ciel de tempete de sable, soleil voile, ruines, arche, trois plans de dunes (coordonnees locales du fond).
float fz_rc(float v, float a, float b, float px)
{
    return saturate(0.5 + (v - a) / px) * saturate(0.5 + (b - v) / px);
}

float fz_ruine(float2 x, float x0, float h, float w, float px)
{
    float u = (x.x - x0) / w;
    if (u < 0.0 || u > 1.0) { return 0.0; }
    float top = 0.0;
    if (u < 0.2) { top = h * u / 0.2; }
    else if (u < 0.55) { top = lerp(h, 0.86 * h, (u - 0.2) / 0.35); }
    else if (u < 0.8) { top = lerp(0.86 * h, 0.95 * h, (u - 0.55) / 0.25); }
    else { top = lerp(0.95 * h, 0.0, (u - 0.8) / 0.2); }
    return fz_rc(x.y, 700.0 - top, 700.0, px);
}

float fz_dune(float2 x, float base, float amp, float f, float ph, float px)
{
    float y = base + sin(x.x * f + ph) * amp + sin(x.x * f * 2.7 + ph * 1.7) * amp * 0.35;
    return saturate(0.5 + (x.y - y) / px);
}

float3 fz_decor(float2 x, float px)
{
    float ty = saturate((x.y + 54.0) / 1188.0);
    float3 c0 = float3(0.0392, 0.0275, 0.0196);
    float3 c1 = float3(0.1451, 0.0941, 0.0549);
    float3 c2 = float3(0.3608, 0.2314, 0.1216);
    float3 c3 = float3(0.2431, 0.1608, 0.0824);
    float3 c4 = float3(0.0471, 0.0314, 0.0196);
    float3 col = c4;
    if (ty < 0.42) { col = lerp(c0, c1, ty / 0.42); }
    else if (ty < 0.6) { col = lerp(c1, c2, (ty - 0.42) / 0.18); }
    else if (ty < 0.66) { col = lerp(c2, c3, (ty - 0.6) / 0.06); }
    else { col = lerp(c3, c4, (ty - 0.66) / 0.34); }
    // soleil voile
    float ds = length(x - float2(1380.0, 600.0)) / 520.0;
    float3 sc = float3(0.8392, 0.5882, 0.3294);
    float sa = 0.0;
    if (ds < 0.08) { sc = lerp(float3(1.0, 0.8392, 0.5882), float3(0.9020, 0.6667, 0.3922), ds / 0.08); sa = lerp(0.6, 0.32, ds / 0.08); }
    else if (ds < 0.35) { sc = lerp(float3(0.9020, 0.6667, 0.3922), float3(0.6667, 0.4314, 0.2157), (ds - 0.08) / 0.27); sa = lerp(0.32, 0.1, (ds - 0.08) / 0.27); }
    else if (ds < 1.0) { sc = lerp(float3(0.6667, 0.4314, 0.2157), float3(0.8392, 0.5882, 0.3294), (ds - 0.35) / 0.65); sa = lerp(0.1, 0.0, (ds - 0.35) / 0.65); }
    col = lerp(col, sc, sa);
    // ruines lointaines
    float ru = 0.0;
    ru = max(ru, fz_ruine(x, 180.0, 120.0, 26.0, px));
    ru = max(ru, fz_ruine(x, 420.0, 200.0, 40.0, px));
    ru = max(ru, fz_ruine(x, 560.0, 90.0, 18.0, px));
    ru = max(ru, fz_ruine(x, 980.0, 260.0, 54.0, px));
    ru = max(ru, fz_ruine(x, 1100.0, 140.0, 22.0, px));
    ru = max(ru, fz_ruine(x, 1620.0, 180.0, 34.0, px));
    ru = max(ru, fz_ruine(x, 1760.0, 110.0, 20.0, px));
    col = lerp(col, float3(0.1176, 0.0784, 0.0471), 0.6 * ru);
    // grande arche effondree
    float2 wa = x - float2(760.0, 740.0);
    float an = atan2(wa.y, wa.x);
    if (an < 0.0) { an = an + 2.0 * fz_pi(); }
    float ca = fz_rc(length(wa), 252.0, 268.0, px) * fz_rc(an * 260.0, 1.05 * fz_pi() * 260.0, 1.62 * fz_pi() * 260.0, px);
    col = lerp(col, float3(0.1176, 0.0784, 0.0471), 0.55 * ca);
    // dunes en trois plans
    col = lerp(col, float3(0.1843, 0.1216, 0.0706), fz_dune(x, 720.0, 26.0, 0.004, 0.5, px));
    col = lerp(col, float3(0.1216, 0.0824, 0.0471), fz_dune(x, 800.0, 40.0, 0.0031, 2.1, px));
    col = lerp(col, float3(0.0706, 0.0471, 0.0275), fz_dune(x, 920.0, 56.0, 0.0024, 4.0, px));
    return col;
}

// Bruit de valeur a mailles periodiques (gw x gh), lissage cubique.
float fz_maille(float ix, float iy, float gw, float gh, float seed)
{
    float x = ix - gw * floor(ix / gw);
    float y = iy - gh * floor(iy / gh);
    return fz_hash(float2(seed + x * 1.31, y * 7.9 + seed * 0.37));
}

float fz_vn(float2 q, float gw, float gh, float seed)
{
    float ix = floor(q.x);
    float iy = floor(q.y);
    float fx = q.x - ix;
    float fy = q.y - iy;
    float tx = fx * fx * (3.0 - 2.0 * fx);
    float ty = fy * fy * (3.0 - 2.0 * fy);
    float a = lerp(fz_maille(ix, iy, gw, gh, seed), fz_maille(ix + 1.0, iy, gw, gh, seed), tx);
    float b = lerp(fz_maille(ix, iy + 1.0, gw, gh, seed), fz_maille(ix + 1.0, iy + 1.0, gw, gh, seed), tx);
    return lerp(a, b, ty);
}

// Couverture d'une bande de brume qui defile (periodique sur la boucle).
float fz_bruit(float2 p, float off, float y0, float h, float gw, float gh, float seed)
{
    float v = (p.y - y0) / h;
    if (v <= 0.0 || v >= 1.0) { return 0.0; }
    float o = off - 1920.0 * floor(off / 1920.0);
    float xt = (p.x + o) / 1920.0;
    float u = (xt - floor(xt)) * gw;
    float n = fz_vn(float2(u, v * gh), gw, gh, seed);
    return pow(n, 2.2) * pow(max(sin(fz_pi() * v), 0.0), 1.6);
}

float3 fz_brume(float3 col, float2 p, float t, float T, float alpha)
{
    float off = t / T * 1920.0;
    float3 res = lerp(col, fz_sable(), alpha * fz_bruit(p, off, 380.0, 520.0, 8.0, 4.0, 101.0));
    return lerp(res, fz_sable(), alpha * fz_bruit(p, off * 2.0, 520.0, 600.0, 16.0, 8.0, 202.0));
}

// Tirage pseudo-aleatoire d'une cellule.
float fz_tir(float a, float b, float seed, float n)
{
    return fz_hash(float2(a * 1.37 + seed * 3.1 + n * 17.3, b * 3.11 + n * 5.2 + seed));
}

// Grains de sable portes par le vent : une trainee par cellule, lignes qui defilent a leur propre vitesse (entiere
// en tours par boucle, donc sans raccord). Retourne (rgb, opacite).
float4 fz_grains(float2 p, float tl, float T, float nr, float nc, float lmin, float lrng, float ep, float a0, float arng,
                 float seed, float vmul, float px)
{
    float rh = 1080.0 / nr;
    float cw = 2320.0 / nc;
    float j = floor(p.y / rh);
    if (j < 0.0 || j >= nr) { return float4(0.0, 0.0, 0.0, 0.0); }
    float tours = 1.0 + floor(fz_tir(j, 0.0, seed, 1.0) * 3.0);
    float v = tours * vmul * 2320.0 / T;
    float u = p.x + 200.0 + v * tl;
    u = u - 2320.0 * floor(u / 2320.0);
    float ci = floor(u / cw);
    float4 best = float4(0.0, 0.0, 0.0, 0.0);
    [loop] for (int i = 0; i < 2; i++)
    {
        float cc = ci - float(i);
        float cx = cc * cw + fz_tir(cc, j, seed, 2.0) * cw;
        float len = lmin + fz_tir(cc, j, seed, 3.0) * lrng;
        float yc = j * rh + 8.0 + fz_tir(cc, j, seed, 4.0) * (rh - 16.0) + sin(2.0 * tl * 6.2831853 / T * 3.0 + cc) * 5.0;
        float a = (a0 + fz_tir(cc, j, seed, 5.0) * arng) * fz_rc(u, cx, cx + len, px) * saturate(0.5 + (0.5 * ep - abs(p.y - yc)) / px);
        if (a > best.w)
        {
            float3 col = float3(0.9098, 0.7608, 0.5412);
            if (fz_tir(cc, j, seed, 6.0) > 0.5) { col = float3(0.7882, 0.6039, 0.3843); }
            best = float4(col, a);
        }
    }
    return best;
}

// Grain de pellicule (superposition a 10 %, quatre motifs) et vignette : appliques au fond seulement.
float fz_ov(float b, float g)
{
    if (b < 0.5) { return 2.0 * b * g; }
    return 1.0 - 2.0 * (1.0 - b) * (1.0 - g);
}

float3 fz_pellicule(float3 col, float2 p, float phase)
{
    float fr = floor(phase * 30.0);
    fr = fr - 4.0 * floor(fr / 4.0);
    float g = fz_hash(floor(p / 3.0) + float2(fr * 37.0, fr * 11.0));
    float3 o = float3(fz_ov(col.x, g), fz_ov(col.y, g), fz_ov(col.z, g));
    col = lerp(col, o, 0.1);
    float t = saturate((length(p - float2(960.0, 540.0)) - 378.0) / 756.0);
    return lerp(col, float3(0.0392, 0.0235, 0.0118), 0.82 * t);
}

// ---------------------------------------------------------------------------------------------------------------
// Bandes geantes du volet de transition Faisceau (mode 3). p : secondes depuis le depart.
// Echelle de leur epaisseur : 1 en 16/9 (et plus etroit), plus grande sur un canevas plus large, pour que quatre
// bandes inclinees de 14 degres couvrent toujours tout le cadre a la coupe.
float fz_echelle(float2 res, float sc)
{
    float ext = res.x * sc * 0.5 * 0.24192 + 540.0 * 0.97030;
    return max(1.0, ext / 756.0);
}

float4 fz_over(float4 dst, float3 c, float a)
{
    float ao = a + dst.w * (1.0 - a);
    float3 rgb = dst.xyz;
    if (ao > 0.00001) { rgb = (c * a + dst.xyz * dst.w * (1.0 - a)) / ao; }
    return float4(rgb, ao);
}

float4 fz_geantes(float2 pl, float p, float px, float secousse, float ws, float larg)
{
    // Demi-largeur du cadre dans le repere incline de 14 degres (marge de 8 px) : au depart, un recul ajoute met chaque
    // bande entierement hors du cadre ; il est resorbe en 50 ms, ensuite la loi d'origine (couverture a 570 ms
    // inchangee). A l'arrivee, la course de sortie est assez longue pour tous les formats.
    float demi = larg * 0.5 * 0.97030 + 130.64 + 8.0;
    float rs = saturate(p / 0.05);
    float recul = max(0.0, demi - 900.0) * (1.0 - rs) * (1.0 - rs);
    float course = max(4800.0, (demi + 1700.0) * 1.25);
    float impact = 0.43;
    float sx = 0.0;
    float sy = 0.0;
    if (p > impact)
    {
        float dd = p - impact;
        float am = 26.0 * exp(-dd * 7.0) * secousse;
        sx = am * sin(dd * 90.0);
        sy = am * 0.6 * cos(dd * 73.0);
    }
    float2 q = pl - float2(960.0 + sx, 540.0 + sy);
    float ca = 0.97030;
    float sa = -0.24192;
    float xl = ca * q.x + sa * q.y;
    float yl = -sa * q.x + ca * q.y;
    float4 acc = float4(0.0, 0.0, 0.0, 0.0);
    [loop] for (int ki = 0; ki < 4; ki++)
    {
        float k = float(ki);
        // cyan et vert partent ensemble (de part et d'autre), puis jaune et rouge a ecarts decroissants
        float r = 0.045;
        if (k < 1.5) { r = 0.0; }
        else if (k < 2.5) { r = 0.025; }
        float sens = 1.0;
        if (k < 0.5) { sens = -1.0; }
        float ein = fz_ein((p - r) / 0.385);
        float eout = fz_ein((p - 0.66) / 0.42);
        float x = sens * (lerp(-4300.0, -1700.0, ein) - recul + eout * course);
        float yc = (k - 1.5) * 400.0 * ws;
        float hb = 200.0 * ws;
        float x0 = x;
        if (sens < 0.0) { x0 = x - 3400.0; }
        float3 bc = fz_bande(k);
        // trainees de vitesse derriere le bord d'attaque
        if (ein > 0.0 && ein < 1.0)
        {
            float cy = fz_rc(yl, yc - hb, yc + hb, px);
            [loop] for (int gi = 1; gi < 4; gi++)
            {
                float g = float(gi);
                float xs = x0 - sens * g * 120.0;
                acc = fz_over(acc, bc, 0.18 / g * fz_rc(xl, xs, xs + 3400.0, px) * cy);
            }
        }
        float cx = fz_rc(xl, x0, x0 + 3400.0, px);
        acc = fz_over(acc, float3(0.0784, 0.0510, 0.0314), cx * fz_rc(yl, yc - hb - 6.0, yc + hb + 6.0, px));
        acc = fz_over(acc, bc, cx * fz_rc(yl, yc - hb + 6.0, yc + hb - 6.0, px));
        // gerbe de sable au bord d'attaque
        float vie = saturate((p - r) / 1.0);
        float bord = x0;
        if (sens > 0.0) { bord = x0 + 3400.0; }
        float u = -sens * (xl - bord);
        if (vie > 0.0 && abs(yl - yc) < 225.0 && u > -45.0 && u < 260.0 * (0.3 + vie) + 45.0)
        {
            float ci = floor(u / 32.0);
            float rj = floor((yl - yc + 220.0) / 40.0);
            float sa2 = 0.0;
            float3 sc2 = float3(0.9255, 0.8157, 0.6039);
            [loop] for (int ii = -2; ii < 3; ii++)
            {
                float cc = ci + float(ii);
                float sd = k * 31.0 + 5.0;
                float u0 = (cc + fz_tir(cc, rj, sd, 1.0)) * 32.0;
                float y0 = (rj + 0.1 + 0.8 * fz_tir(cc, rj, sd, 2.0)) * 40.0 - 220.0;
                float w = 6.0 + fz_tir(cc, rj, sd, 3.0) * 30.0;
                float lo = u0;
                if (sens > 0.0) { lo = u0 - w; }
                float ex = 0.0;
                if (fz_tir(cc, rj, sd, 5.0) < 0.85 && u0 >= 0.0 && u0 <= 260.0 * (0.3 + vie)) { ex = 1.0; }
                float a = ex * fz_rc(u, lo, lo + w, px) * fz_rc(yl - yc, y0, y0 + 2.5, px);
                if (a > sa2)
                {
                    sa2 = a;
                    sc2 = float3(0.9255, 0.8157, 0.6039);
                    if (fz_tir(cc, rj, sd, 4.0) < 0.5) { sc2 = float3(0.7882, 0.6, 0.3686); }
                }
            }
            acc = fz_over(acc, sc2, sa2 * (0.35 * (1.0 - vie) + 0.1));
        }
    }
    return acc;
}

// Volet de transition (1200 ms, coupe a 570 ms) : bandes geantes, puis eclair bref et nuage de poussiere a l'impact.
// Hors des bandes, transparent.
float4 fz_volet(float2 uv, float2 res, float progress, float4 geo)
{
    if (progress < 0.0) { return float4(0.0, 0.0, 0.0, 0.0); }
    float sc = 1080.0 / res.y;
    float2 pl = float2((uv.x - 0.5) * res.x * sc + 960.0, uv.y * 1080.0);
    float p = progress * 1.2;
    float4 acc = geo;
    float dd = p - 0.43;
    if (dd > 0.0)
    {
        acc = fz_over(acc, float3(1.0, 0.9529, 0.8627), 0.75 * exp(-dd * 28.0));
        float al = 0.24 * exp(-dd * 4.0) * saturate(dd * 20.0);
        float v = pl.y / 1080.0;
        if (v > 0.0 && v < 1.0)
        {
            float fv = pow(max(sin(fz_pi() * v), 0.0), 1.6);
            float u1 = (pl.x + dd * 400.0) / 2496.0;
            float u2 = (pl.x + 200.0 - dd * 300.0) / 2496.0;
            if (u1 > 0.0 && u1 < 1.0) { acc = fz_over(acc, fz_sable(), al * pow(fz_vn(float2(u1 * 8.0, v * 4.0), 8.0, 4.0, 101.0), 2.2) * fv); }
            if (u2 > 0.0 && u2 < 1.0) { acc = fz_over(acc, fz_sable(), al * pow(fz_vn(float2(u2 * 16.0, v * 8.0), 16.0, 8.0, 202.0), 2.2) * fv); }
        }
    }
    return acc;
}


// ---------------------------------------------------------------------------------------------------------------
// Courbe de Bezier cubique (0,0)-(x1,y1)-(x2,y2)-(1,1) : y en fonction de x, par iterations de Newton (la courbe est
// monotone pour les deux jeux de points de la reference : cubic-bezier(0.77, 0, 0.175, 1) et (0.23, 1, 0.32, 1)).
float fz_bez(float x, float x1, float y1, float x2, float y2)
{
    float t = saturate(x);
    float u = t;
    [loop] for (int i = 0; i < 7; i++)
    {
        float v = 1.0 - u;
        float bx = 3.0 * v * v * u * x1 + 3.0 * v * u * u * x2 + u * u * u;
        float dx = 3.0 * (v * v * x1 + 2.0 * v * u * (x2 - x1) + u * u * (1.0 - x2));
        u = clamp(u - (bx - t) / max(dx, 0.2), 0.0, 1.0);
    }
    float w = 1.0 - u;
    return 3.0 * w * w * u * y1 + 3.0 * w * u * u * y2 + u * u * u;
}

// Portion visible d'une bande (couleur k : 0 cyan, 1 vert, 2 jaune, 3 rouge) a l'instant u de la composition, en
// fraction de sa longueur : le trio se dessine en vague (vert a 0 s sur 2,6 s, jaune a 0,26 s sur 2,45 s, rouge a
// 0,44 s sur 2,3 s), le cyan part a 2,45 s sur 2,4 s depuis l'autre extremite de son trace.
float2 fz_visible(float u, float k)
{
    float r = 0.0;
    float d = 2.6;
    float x1 = 0.77;
    float y1 = 0.0;
    float x2 = 0.175;
    if (k > 1.5) { r = 0.26; d = 2.45; }
    if (k > 2.5) { r = 0.44; d = 2.3; }
    if (k < 0.5) { r = 2.45; d = 2.4; x1 = 0.23; y1 = 1.0; x2 = 0.32; }
    float b = fz_bez((u - r) / d, x1, y1, x2, 1.0);
    if (k < 0.5) { return float2(1.0 - b, 1.0); }
    return float2(0.0, b);
}

// Tables de geometrie : une bande par entree, cle = 4 * composition + couleur. A, B : voir geometrie.mjs.
// A = (x0, y0, cap, longueur de la premiere droite), B = (virage en radians, rayon, longueur de la seconde droite, 0).
// Compositions : 0 logo, 1 ouverture, 2 confluence, 3 epingle, 4 eventail, 5 partage, 6 perspective (unites de sol).
// DEBUT TABLES (genere par tools/shaders/faisceau/geometrie.mjs, ne pas modifier a la main)
float4 fz_laneA(float key)
{
    if (key < 0.5) { return float4(944.094, -139.552, 1.082104, 604.000); } // logo 0
    else if (key < 1.5) { return float4(1033.621, -137.321, 1.082104, 1536.000); } // logo 1
    else if (key < 2.5) { return float4(1121.270, -138.622, 1.082104, 1536.000); } // logo 2
    else if (key < 3.5) { return float4(1208.919, -139.923, 1.082104, 1540.000); } // logo 3
    else if (key < 4.5) { return float4(1263.000, -136.000, 1.570796, 496.000); } // ouverture 0
    else if (key < 5.5) { return float4(1341.000, -136.000, 1.570796, 1352.000); } // ouverture 1
    else if (key < 6.5) { return float4(1419.000, -136.000, 1.570796, 1352.000); } // ouverture 2
    else if (key < 7.5) { return float4(1497.000, -136.000, 1.570796, 496.000); } // ouverture 3
    else if (key < 8.5) { return float4(809.139, -139.232, 1.082104, 728.000); } // confluence 0
    else if (key < 9.5) { return float4(721.490, -137.932, 1.082104, 768.000); } // confluence 1
    else if (key < 10.5) { return float4(-136.301, 740.850, 0.000000, 1120.000); } // confluence 2
    else if (key < 11.5) { return float4(-136.301, 818.850, 0.000000, 1120.000); } // confluence 3
    else if (key < 12.5) { return float4(1505.697, -136.935, 1.082104, 648.000); } // epingle 0
    else if (key < 13.5) { return float4(1416.170, -139.165, 1.082104, 692.000); } // epingle 1
    else if (key < 14.5) { return float4(1328.522, -137.865, 1.082104, 732.000); } // epingle 2
    else if (key < 15.5) { return float4(1240.873, -136.564, 1.082104, 772.000); } // epingle 3
    else if (key < 16.5) { return float4(1326.000, -136.000, 1.570796, 336.000); } // eventail 0
    else if (key < 17.5) { return float4(1404.000, -136.000, 1.570796, 336.000); } // eventail 1
    else if (key < 18.5) { return float4(1482.000, -136.000, 1.570796, 336.000); } // eventail 2
    else if (key < 19.5) { return float4(1560.000, -136.000, 1.570796, 1352.000); } // eventail 3
    else if (key < 20.5) { return float4(-6.074, -139.868, 1.082104, 679.358); } // partage 0
    else if (key < 21.5) { return float4(83.084, -138.331, 1.082104, 686.144); } // partage 1
    else if (key < 22.5) { return float4(170.682, -139.727, 1.082104, 646.252); } // partage 2
    else if (key < 23.5) { return float4(260.153, -137.601, 1.082104, 602.371); } // partage 3
    else if (key < 24.5) { return float4(-0.133065, 0.500000, 1.570796, 80.000000); } // perspective 0
    else if (key < 25.5) { return float4(0.122312, 0.500000, 1.570796, 1.600000); } // perspective 1
    else if (key < 26.5) { return float4(0.377688, 0.500000, 1.570796, 1.600000); } // perspective 2
    else if (key < 27.5) { return float4(0.633065, 0.500000, 1.570796, 1.600000); } // perspective 3
    return float4(0.0, 0.0, 0.0, 0.0);
}

float4 fz_laneB(float key)
{
    if (key < 0.5) { return float4(0.488692, 1218.000, 252.000, 0.0); } // logo 0
    else if (key < 1.5) { return float4(0.000000, 1.000, 0.000, 0.0); } // logo 1
    else if (key < 2.5) { return float4(0.000000, 1.000, 0.000, 0.0); } // logo 2
    else if (key < 3.5) { return float4(0.000000, 1.000, 0.000, 0.0); } // logo 3
    else if (key < 4.5) { return float4(0.488692, 812.000, 540.000, 0.0); } // ouverture 0
    else if (key < 5.5) { return float4(0.000000, 1.000, 0.000, 0.0); } // ouverture 1
    else if (key < 6.5) { return float4(0.000000, 1.000, 0.000, 0.0); } // ouverture 2
    else if (key < 7.5) { return float4(-0.488692, 812.000, 540.000, 0.0); } // ouverture 3
    else if (key < 8.5) { return float4(-0.558505, 429.000, 858.000, 0.0); } // confluence 0
    else if (key < 9.5) { return float4(-0.558505, 507.000, 902.000, 0.0); } // confluence 1
    else if (key < 10.5) { return float4(0.523599, 507.000, 822.000, 0.0); } // confluence 2
    else if (key < 11.5) { return float4(0.523599, 429.000, 686.000, 0.0); } // confluence 3
    else if (key < 12.5) { return float4(3.141593, 351.000, 1024.000, 0.0); } // epingle 0
    else if (key < 13.5) { return float4(3.141593, 273.000, 980.000, 0.0); } // epingle 1
    else if (key < 14.5) { return float4(3.141593, 195.000, 940.000, 0.0); } // epingle 2
    else if (key < 15.5) { return float4(3.141593, 117.000, 900.000, 0.0); } // epingle 3
    else if (key < 16.5) { return float4(0.488692, 851.252, 700.000, 0.0); } // eventail 0
    else if (key < 17.5) { return float4(0.340654, 1221.180, 648.000, 0.0); } // eventail 1
    else if (key < 18.5) { return float4(0.175415, 2371.521, 612.000, 0.0); } // eventail 2
    else if (key < 19.5) { return float4(0.000000, 1.000, 0.000, 0.0); } // eventail 3
    else if (key < 20.5) { return float4(0.488692, 1218.000, 188.000, 0.0); } // partage 0
    else if (key < 21.5) { return float4(-1.082104, 624.000, 1100.000, 0.0); } // partage 1
    else if (key < 22.5) { return float4(-1.082104, 546.000, 1100.000, 0.0); } // partage 2
    else if (key < 23.5) { return float4(-1.082104, 468.000, 1100.000, 0.0); } // partage 3
    else if (key < 24.5) { return float4(0.000000, 1.000000, 0.000000, 0.0); } // perspective 0
    else if (key < 25.5) { return float4(-0.488692, 2.627688, 80.000000, 0.0); } // perspective 1
    else if (key < 26.5) { return float4(-0.488692, 2.372312, 80.000000, 0.0); } // perspective 2
    else if (key < 27.5) { return float4(-0.488692, 2.116935, 80.000000, 0.0); } // perspective 3
    return float4(0.0, 1.0, 0.0, 0.0);
}

float2 fz_foyer(float c)
{
    if (c < 0.5) { return float2(1426.59, 536.27); } // logo
    else if (c < 1.5) { return float2(1380.00, 547.36); } // ouverture
    else if (c < 2.5) { return float2(1055.35, 721.95); } // confluence
    else if (c < 3.5) { return float2(1392.68, 465.59); } // epingle
    else if (c < 4.5) { return float2(1380.72, 546.14); } // eventail
    else if (c < 5.5) { return float2(856.60, 565.11); } // partage
    else if (c < 6.5) { return float2(960.00, 360.00); } // perspective
    return float2(960.0, 540.0);
}
// FIN TABLES

// Projection d'un point sur une bande (droite, arc, droite) : (abscisse curviligne, ecart signe, 1 si le point se
// projette sur la bande, Z du point de la bande). Les troncons sont prolonges de ext pour ne laisser aucune fissure.
float4 fz_proj3(float2 q, float4 a, float4 b, float ext)
{
    float best = 1.0e9;
    float4 res = float4(0.0, 0.0, 0.0, 0.0);
    float2 pos = a.xy;
    float th = a.z;
    float s0 = 0.0;
    [loop] for (int i = 0; i < 3; i++)
    {
        float len = a.w;
        float k = 0.0;
        if (i == 1) { len = abs(b.x) * b.y; k = sign(b.x) / b.y; }
        if (i == 2) { len = b.z; }
        float2 d = float2(cos(th), sin(th));
        float2 n = float2(-d.y, d.x);
        float2 v = q - pos;
        float s = dot(v, d);
        float off = dot(v, n);
        float zp = pos.y + d.y * s;
        float2 e = pos + d * len;
        float th2 = th;
        if (abs(k) > 0.0)
        {
            float r = 1.0 / k;
            float sg = sign(k);
            float2 w = q - (pos + n * r);
            float al = atan2(sg * w.x, -sg * w.y);
            float dl = (al - th) * sg;
            dl = dl - 6.2831853 * floor(dl / 6.2831853);
            if (dl > 6.2831853 - ext * abs(k)) { dl = dl - 6.2831853; }
            s = dl / abs(k);
            off = sg * (abs(r) - length(w));
            zp = pos.y + (d.x - cos(th + k * s)) / k;
            th2 = th + k * len;
            e = pos + n * r + float2(sin(th2), -cos(th2)) * r;
        }
        if (len > 0.0001 && s >= -ext && s <= len + ext && abs(off) < best)
        {
            best = abs(off);
            res = float4(s0 + s, off, 1.0, zp);
        }
        pos = e;
        th = th2;
        s0 = s0 + len;
    }
    return res;
}

// Sol de la composition en perspective : sol, halo du soleil et ligne d'horizon, en fondu (a : 0 a 1).
float3 fz_sol(float3 col, float2 pw, float pxw, float a)
{
    float dy = pw.y - 360.0;
    float t = saturate(dy / 720.0);
    float3 sc = lerp(float3(0.1647, 0.1059, 0.0588), float3(0.0902, 0.0588, 0.0314), saturate(t / 0.25));
    if (t > 0.25) { sc = lerp(float3(0.0902, 0.0588, 0.0314), float3(0.0392, 0.0235, 0.0157), (t - 0.25) / 0.75); }
    col = lerp(col, sc, a * saturate(0.5 + dy / pxw));
    float rr = length(pw - float2(960.0, 360.0)) / 700.0;
    float3 hc = lerp(float3(1.0, 0.8392, 0.5882), float3(0.8627, 0.5882, 0.3137), saturate(rr / 0.1));
    float ha = lerp(0.5, 0.22, saturate(rr / 0.1));
    if (rr > 0.1)
    {
        hc = lerp(float3(0.8627, 0.5882, 0.3137), float3(0.6275, 0.3922, 0.1961), saturate((rr - 0.1) / 0.9));
        ha = lerp(0.22, 0.0, saturate((rr - 0.1) / 0.9));
    }
    col = lerp(col, hc, a * ha);
    return lerp(col, float3(0.9020, 0.7059, 0.4706), a * 0.35 * saturate(0.5 + (1.0 - abs(dy)) / pxw));
}

// Composition courante : les quatre bandes en aplat (ordre cyan, vert, jaune, rouge, la derniere dessinee par-dessus).
// pw : point dans le repere de la composition (apres la camera), pxw : taille d'un pixel dans ce repere, u : temps de la
// composition, tl : temps de la boucle.
float3 fz_compo(float3 col, float2 pw, float pxw, float c, float u, float tl)
{
    float persp = 0.0;
    if (c > 5.5) { persp = 1.0; }
    float2 q = pw;
    float pxq = pxw;
    float pxz = pxw;
    float hw = 29.0;
    float ext = 4.0;
    float ok = 1.0;
    float touche = 0.0;
    if (persp > 0.5)
    {
        // Sol vu en perspective : le point de l'ecran est ramene sur le sol (X, Z), la hauteur de la camera passe de
        // 0,9 a 1,0 en douceur sur 8 s.
        float hc = lerp(0.9, 1.0, fz_ease(u / 8.0));
        col = fz_sol(col, pw, pxw, fz_ease(u / 1.2));
        float dy = pw.y - 360.0;
        ok = 0.0;
        if (dy > 0.5)
        {
            float zz = hc * 1150.0 / dy;
            q = float2((pw.x - 960.0) * zz / 1150.0, zz);
            pxq = zz / 1150.0 * pxw;
            pxz = zz * zz / (hc * 1150.0) * pxw;
            ok = 1.0;
        }
        hw = 0.095;
        ext = 0.004;
    }
    [loop] for (int ki = 0; ki < 4; ki++)
    {
        float k = float(ki);
        float key = c * 4.0 + k;
        float4 la = fz_laneA(key);
        float4 lb = fz_laneB(key);
        float2 vis = fz_visible(u, k);
        if (k > 0.5) { touche = max(touche, vis.y); }
        float tot = la.w + abs(lb.x) * lb.y + lb.z;
        float4 pr = fz_proj3(q, la, lb, ext);
        // Abscisse de coupe : la longueur le long de la bande, ou (en perspective) la profondeur, qui suit l'echelle
        // logarithmique de 0,75 a 60.
        float ca = vis.x * tot;
        float cb = vis.y * tot;
        float cc = pr.x;
        float pc = pxq;
        float ns = tot / 4.0;
        if (persp > 0.5)
        {
            ca = 0.75 * pow(80.0, vis.x);
            cb = 0.75 * pow(80.0, vis.y);
            cc = pr.w;
            pc = pxz;
            ns = 420.0;
        }
        float cv = saturate(0.5 + (hw - abs(pr.y)) / pxq) * saturate(0.5 + (cc - ca) / pc) * saturate(0.5 + (cb - cc) / pc) * pr.z * ok;
        if ((vis.y - vis.x) * ns < 1.0) { cv = 0.0; }
        col = lerp(col, fz_bande(k), cv);
    }
    if (persp > 0.5)
    {
        // Eclat du soleil quand les bandes touchent l'horizon.
        float e = pow(saturate(touche), 6.0) * (0.75 + 0.25 * sin(tl * 5.0));
        float rr = saturate(length(pw - float2(960.0, 360.0)) / 360.0);
        float3 ec = lerp(float3(1.0, 0.9216, 0.7451), float3(1.0, 0.7451, 0.4314), saturate(rr / 0.15));
        float ea = lerp(0.85, 0.4, saturate(rr / 0.15)) * e;
        if (rr > 0.15)
        {
            ec = lerp(float3(1.0, 0.7451, 0.4314), float3(1.0, 0.6275, 0.3137), (rr - 0.15) / 0.85);
            ea = lerp(0.4, 0.0, (rr - 0.15) / 0.85) * e;
        }
        col = min(col + ec * ea, float3(1.0, 1.0, 1.0));
    }
    return col;
}

// Composition courante d'un ecran, a l'instant tl de sa boucle de 30 s : (composition, duree, temps dans la composition).
// Debut : confluence, eventail, logo (10 s chacun) ; pause : epingle, ouverture (15 s) ; fin : partage 12 s, perspective 18 s.
float3 fz_plan(float mode, float tl)
{
    float c = 2.0;
    float dur = 10.0;
    float u = tl;
    if (mode < 0.5)
    {
        if (tl >= 10.0) { c = 4.0; u = tl - 10.0; }
        if (tl >= 20.0) { c = 0.0; u = tl - 20.0; }
    }
    else if (mode < 1.5)
    {
        c = 3.0;
        dur = 15.0;
        if (tl >= 15.0) { c = 1.0; u = tl - 15.0; }
    }
    else
    {
        c = 5.0;
        dur = 12.0;
        if (tl >= 12.0) { c = 6.0; dur = 18.0; u = tl - 12.0; }
    }
    return float3(c, dur, u);
}

// ---------------------------------------------------------------------------------------------------------------
// Passages (enchainement entre compositions, transitions de scene, balayage du zero). pp : avancement de 0 a 1 ; le
// front a traverse l'ecran a 85 % de la duree. xmin, xmax : etendue du canevas dans le repere logique (0 a 1920 en 16/9).
float fz_cb(float x, float y)
{
    float xx = x - 96.0 * floor(x / 96.0);
    float yy = y - 256.0 * floor(y / 256.0);
    if (fz_hash(float2(xx * 1.9 + 31.0, yy * 2.7 + 17.0)) > 0.55) { return 1.0; }
    return 0.0;
}

// Grain mordant : cellules opaques ou transparentes au hasard, lissees comme une image agrandie (q en pixels de l'image 96 x 256).
float fz_mord(float2 q)
{
    float2 f = q - float2(0.5, 0.5);
    float ix = floor(f.x);
    float iy = floor(f.y);
    float fx = f.x - ix;
    float fy = f.y - iy;
    float a = lerp(fz_cb(ix, iy), fz_cb(ix + 1.0, iy), fx);
    float b = lerp(fz_cb(ix, iy + 1.0), fz_cb(ix + 1.0, iy + 1.0), fx);
    return lerp(a, b, fy);
}

// Les quatre bandes a 28 degres : position du front (le cyan en tete) et abscisse d'un point dans le repere incline.
float fz_rub_tete(float trav, float xmin, float xmax)
{
    float smin = xmin * 0.88294759 - 1080.0 * 0.46947156;
    float smax = xmax * 0.88294759;
    return lerp(smin - 40.0, smax + 292.0 + 40.0, trav);
}

float fz_rub_u(float2 pl)
{
    return pl.x * 0.88294759 - pl.y * 0.46947156;
}

float3 fz_rub_dessus(float3 col, float2 pl, float s, float px)
{
    float u = fz_rub_u(pl);
    [loop] for (int k = 0; k < 4; k++)
    {
        float hi = s - float(k) * 78.0;
        float cv = saturate(0.5 + (u - (hi - 58.0)) / px) * saturate(0.5 + (hi - u) / px);
        col = lerp(col, fz_bande(float(k)), cv);
    }
    return col;
}

// Part du dessin effacee par le front de sable (0 : intact, 1 : efface) : degrade, puis grain qui mord devant le front.
float fz_sable_efface(float2 pl, float x)
{
    float e = saturate((pl.x - (x - 160.0)) / 380.0);
    float yy = (pl.y + 60.0) * 256.0 / 1200.0;
    float m1 = 0.0;
    float m2 = 0.0;
    if (pl.x > x - 260.0 && pl.x < x + 80.0) { m1 = 0.85 * fz_mord(float2((pl.x - (x - 260.0)) * 96.0 / 340.0, yy)); }
    if (pl.x > x - 440.0 && pl.x < x - 180.0) { m2 = 0.45 * fz_mord(float2((pl.x - (x - 440.0)) * 96.0 / 260.0, yy)); }
    return 1.0 - (1.0 - e) * (1.0 - m1) * (1.0 - m2);
}

// Nuage de poussiere et grains portes par la rafale, devant le front d'abscisse x : (rgb, opacite).
float4 fz_poussiere(float2 pl, float x, float pd, float t, float sc)
{
    float env = sin(fz_pi() * saturate(pd / 0.95));
    float d = t * 140.0 - 480.0 * floor(t * 140.0 / 480.0);
    float d2 = d * 1.7 - 480.0 * floor(d * 1.7 / 480.0);
    float n1 = fz_bruit(pl, d * 4.0, 0.0, 1080.0, 8.0, 4.0, 101.0);
    float n2 = fz_bruit(pl, d2 * 4.0, 80.0, 1000.0, 16.0, 8.0, 202.0);
    float ad = 1.0 - (1.0 - n1) * (1.0 - n2);
    float g = (pl.x - (x - 280.0)) / 1480.0;
    float mk = 0.0;
    if (g > 0.0 && g < 0.2) { mk = g / 0.2; }
    else if (g >= 0.2 && g < 0.45) { mk = lerp(1.0, 0.55, (g - 0.2) / 0.25); }
    else if (g >= 0.45 && g < 1.0) { mk = lerp(0.55, 0.0, (g - 0.45) / 0.55); }
    float a1 = ad * mk * 0.95 * env;
    float4 acc = float4(fz_sable(), 1.0 - (1.0 - a1) * (1.0 - a1));
    // grains : une trainee par cellule de 96 x 40, qui derive avec la rafale
    float gx = pl.x - (x - 120.0) + pd * 450.0;
    float ci = floor(gx / 96.0);
    float rj = floor(pl.y / 40.0);
    float ga = 0.0;
    float3 gc = float3(0.9098, 0.7608, 0.5412);
    [loop] for (int i = 0; i < 3; i++)
    {
        float cc = ci - float(i);
        float st = (cc + fz_tir(cc, rj, 91.0, 1.0)) * 96.0;
        float len = 40.0 + fz_tir(cc, rj, 91.0, 2.0) * 120.0;
        float yc = (rj + fz_tir(cc, rj, 91.0, 3.0)) * 40.0;
        float r4 = fz_tir(cc, rj, 91.0, 4.0);
        float a = env * (0.25 + 0.5 * r4) * (1.0 - saturate((st - 120.0) / 900.0));
        a = a * fz_rc(gx, st, st + len, sc) * fz_rc(pl.y, yc, yc + 2.6, sc);
        if (st < 0.0 || st > 1000.0) { a = 0.0; }
        if (a > ga)
        {
            ga = a;
            gc = float3(0.9098, 0.7608, 0.5412);
            if (r4 > 0.5) { gc = float3(0.7882, 0.6039, 0.3843); }
        }
    }
    return fz_over(acc, gc, ga);
}

// Lueur du soleil (intensite i de 0 a 1) : halo et trainee horizontale, a AJOUTER a l'image.
float3 fz_lueur_ajout(float2 pl, float i)
{
    float rr = length(pl - float2(1380.0, 600.0)) / lerp(260.0, 2300.0, i);
    float3 c = lerp(float3(1.0, 0.9255, 0.7843), float3(1.0, 0.7686, 0.4706), saturate(rr / 0.25));
    float a = lerp(0.95, 0.55, saturate(rr / 0.25)) * i;
    if (rr > 0.25)
    {
        c = lerp(float3(1.0, 0.7686, 0.4706), float3(0.7843, 0.4706, 0.2353), saturate((rr - 0.25) / 0.75));
        a = lerp(0.55, 0.0, saturate((rr - 0.25) / 0.75)) * i;
    }
    float3 add = c * a;
    float h = lerp(6.0, 220.0, i);
    float m = 1.0 - abs(pl.y - 600.0) / h;
    if (m > 0.0)
    {
        add = add + lerp(float3(1.0, 0.7843, 0.5098), float3(1.0, 0.9098, 0.7451), m) * (0.8 * i * m);
    }
    return add;
}

// Intensite de la lueur au passage p : monte jusqu'a 0,45 puis se retire.
float fz_lueur_i(float p)
{
    return fz_ease(p / 0.45) * (1.0 - fz_ease((p - 0.5) / 0.45));
}

// Part de la composition effacee par le passage choisi (0 : intacte, 1 : effacee).
float fz_efface(float2 pl, float pp, float chain, float sc, float xmin, float xmax)
{
    float tr = fz_eio(pp / 0.85);
    float e = fz_ease((pp - 0.18) / 0.3);
    if (chain < 0.5) { e = saturate(0.5 + (fz_rub_tete(tr, xmin, xmax) - fz_rub_u(pl)) / sc); }
    else if (chain < 1.5) { e = fz_sable_efface(pl, lerp(xmax + 350.0, xmin - 700.0, tr)); }
    return e;
}

// Ce que le passage dessine par-dessus : bandes, poussiere ou lueur.
float3 fz_dessus(float3 col, float2 pl, float pp, float chain, float sc, float xmin, float xmax, float4 dust)
{
    float tr = fz_eio(pp / 0.85);
    if (chain < 0.5) { return fz_rub_dessus(col, pl, fz_rub_tete(tr, xmin, xmax), sc); }
    if (chain < 1.5) { return lerp(col, dust.xyz, dust.w); }
    float i = fz_lueur_i(pp);
    if (i <= 0.0) { return col; }
    col = min(col + fz_lueur_ajout(pl, i), float3(1.0, 1.0, 1.0));
    return lerp(col, float3(1.0, 0.8392, 0.6275), 0.32 * i);
}

// ---------------------------------------------------------------------------------------------------------------
// Transitions de scene (modes 4 a 6, progress de 0 a 1, coupe a 0,5) : transparentes hors de ce qu'elles dessinent ;
// a la coupe l'ecran est entierement couvert (par le decor, un mur de poussiere ou la lueur du soleil).
float4 fz_mur(float2 pl, float x, float p, float t)
{
    float d = t * 320.0 - 960.0 * floor(t * 320.0 / 960.0);
    float d2 = d * 1.6 - 960.0 * floor(d * 1.6 / 960.0);
    float3 w = float3(0.4314, 0.3216, 0.2039);
    w = lerp(w, fz_sable(), fz_bruit(pl, d * 2.0, 0.0, 1080.0, 8.0, 4.0, 101.0));
    w = lerp(w, fz_sable(), 0.7 * fz_bruit(pl, d2 * 2.0, 0.0, 1080.0, 16.0, 8.0, 202.0));
    float m = saturate((pl.x - (x - 240.0)) / 400.0);
    float mg = fz_mord(pl * 0.5);
    if (pl.x > x - 280.0 && pl.x < x + 40.0) { m = m * (1.0 - 0.8 * mg); }
    if (p >= 0.5)
    {
        // retombee : le mur s'effrite puis disparait
        float f = 1.0 - fz_ease((p - 0.5) / 0.5);
        m = m * (1.0 - (1.0 - f) * mg) * (1.0 - (1.0 - f) * 0.9);
        // le reste du mur s'estompe sur la fin : aucun saut quand la transition s'acheve
        m = m * (1.0 - fz_ease(saturate((p - 0.88) / 0.12)));
    }
    return float4(w, m);
}

float4 fz_trans_scene(float2 pl, float sc, float xmin, float xmax, float mode, float t, float p, float3 dcol, float4 dust)
{
    float4 acc = float4(0.0, 0.0, 0.0, 0.0);
    if (mode < 4.5)
    {
        // Rubans : le premier passage recouvre de decor ce qu'il a depasse, le second decouvre la scene d'arrivee.
        float q = p / 0.5;
        if (p >= 0.5) { q = (p - 0.5) / 0.5; }
        float s = fz_rub_tete(fz_eio(q), xmin, xmax);
        float u = fz_rub_u(pl);
        float cv = saturate(0.5 + ((s - 292.0) - u) / sc);
        if (p >= 0.5) { cv = saturate(0.5 + (u - s) / sc); }
        acc = float4(dcol, cv);
        [loop] for (int k = 0; k < 4; k++)
        {
            float hi = s - float(k) * 78.0;
            float bv = saturate(0.5 + (u - (hi - 58.0)) / sc) * saturate(0.5 + (hi - u) / sc);
            acc = fz_over(acc, fz_bande(float(k)), bv);
        }
    }
    else if (mode < 5.5)
    {
        // Vent de sable : un mur de poussiere traverse l'ecran avec le vent, puis retombe en s'effritant.
        float x = xmin - 500.0;
        if (p < 0.5) { x = lerp(xmax + 350.0, xmin - 500.0, fz_eio(p / 0.5)); }
        acc = fz_mur(pl, x, p, t);
        // la poussiere portee par le vent s'estompe sur la fin : aucun saut quand la transition s'acheve
        acc = fz_over(acc, dust.xyz, dust.w * (1.0 - fz_ease(saturate((p - 0.88) / 0.12))));
    }
    else
    {
        // Eclat de soleil : la lumiere monte jusqu'au blanc chaud, qui couvre tout a la coupe, puis se retire.
        float i = fz_ease(p / 0.5);
        if (p >= 0.5) { i = 1.0 - fz_ease((p - 0.5) / 0.5); }
        float li = fz_lueur_i(0.45 * i);
        float3 add = fz_lueur_ajout(pl, li);
        float aa = saturate(max(add.x, max(add.y, add.z)));
        acc = fz_over(acc, add / max(aa, 0.0001), aa);
        acc = fz_over(acc, float3(1.0, 0.8392, 0.6275), 0.32 * li);
        acc = fz_over(acc, float3(1.0, 0.9412, 0.8471), pow(i, 2.2));
    }
    return acc;
}

// Ecran d'attente complet (opaque) : decor, composition courante (avec le passage qui l'efface), sable et brume
// au premier plan, puis le balayage du zero du compte a rebours par-dessus.
float4 fz_ecran(float2 p, float sc, float xmin, float xmax, float mode, float phase, float tl, float sweep, float chain, float3 dcol, float4 dust)
{
    float T = fz_periode(mode);

    // Fond : ciel, brume, sable porte par le vent, grain de pellicule et vignette (les bandes gardent leurs couleurs).
    float3 col = dcol;
    col = fz_brume(col, p, tl, T, 0.18);
    float4 gg = fz_grains(p, tl, T, 12.0, 12.0, 10.0, 30.0, 1.6, 0.28, 0.3, 11.0, 1.0, sc);
    col = lerp(col, gg.xyz, gg.w);
    col = fz_pellicule(col, p, phase);

    // Composition courante : camera presque immobile (rapprochement lent de 1 a 1,04 centre sur le dessin), une seule
    // composition a l'ecran a la fois.
    float3 plan = fz_plan(mode, tl);
    float zc = 1.0 + 0.04 * saturate(plan.z / plan.y);
    float2 fo = fz_foyer(plan.x);
    float2 pw = fo + (p - fo) / zc;
    float3 dessin = fz_compo(col, pw, sc / zc, plan.x, plan.z, tl);
    // Dans les 1,6 dernieres secondes, le passage choisi efface la composition ; il a traverse l'ecran a 85 % de sa duree.
    float pp = (plan.z - (plan.y - 1.6)) / 1.6;
    float er = 0.0;
    if (pp > 0.0) { er = fz_efface(p, pp, chain, sc, xmin, xmax); }
    col = lerp(col, dessin, 1.0 - er);
    if (pp > 0.0) { col = fz_dessus(col, p, pp, chain, sc, xmin, xmax, dust); }

    // Sable au premier plan et voile de poussiere.
    float4 g2 = fz_grains(p, tl, T, 8.0, 8.0, 30.0, 90.0, 2.2, 0.18, 0.3, 53.0, 1.0, sc);
    col = lerp(col, g2.xyz, g2.w);
    col = fz_brume(col, p, tl * 1.5, T, 0.07);

    // Balayage du zero du compte a rebours : le faisceau traverse l'ecran une fois, sans rien effacer.
    if (sweep >= 0.0)
    {
        col = fz_rub_dessus(col, p, fz_rub_tete(fz_eio(sweep), xmin, xmax), sc);
    }
    return float4(saturate(col), 1.0);
}

// Point d'entree : les parties lourdes (decor, nuage de poussiere, bandes geantes) n'existent qu'en un exemplaire, ce qui
// garde D3DCompile rapide. tighten n'est plus utilise.
float4 fz_dessin(float2 uv, float2 res, float mode, float phase, float tighten, float sweep, float progress, float chain)
{
    float sc = 1080.0 / res.y;
    float2 pl = float2((uv.x - 0.5) * res.x * sc + 960.0, uv.y * 1080.0);
    float xmin = 960.0 - res.x * sc * 0.5;
    float xmax = 960.0 + res.x * sc * 0.5;
    if (mode > 2.5 && mode < 3.5)
    {
        float4 geo = float4(0.0, 0.0, 0.0, 0.0);
        if (progress >= 0.0) { geo = fz_geantes(pl, progress * 1.2, sc, 1.0, fz_echelle(res, sc), res.x * sc); }
        return fz_volet(uv, res, progress, geo);
    }
    if (mode > 3.5 && progress < 0.0) { return float4(0.0, 0.0, 0.0, 0.0); }
    float T = fz_periode(mode);
    float tl = phase - T * floor(phase / T);
    // Decor (le zoom lent ne concerne que les ecrans, pas les rideaux des transitions de scene).
    float zd = 1.0;
    if (mode < 2.5) { zd = 1.0 + 0.02 * sin(2.0 * fz_pi() * tl / T); }
    float3 dcol = fz_decor(pl / zd, sc / zd);
    // Nuage de poussiere du passage Vent de sable (enchainement ou transition de scene).
    float3 plan = fz_plan(mode, tl);
    float pp = (plan.z - (plan.y - 1.6)) / 1.6;
    float pd = clamp(pp, 0.0, 0.95);
    float td = tl;
    if (mode > 3.5) { pd = clamp(progress, 0.0, 0.95); td = phase; }
    float4 dust = fz_poussiere(pl, lerp(xmax + 350.0, xmin - 700.0, fz_eio(pd / 0.85)), pd, td, sc);
    if (mode > 3.5) { return fz_trans_scene(pl, sc, xmin, xmax, mode, phase, progress, dcol, dust); }
    return fz_ecran(pl, sc, xmin, xmax, mode, phase, tl, sweep, chain, dcol, dust);
}
