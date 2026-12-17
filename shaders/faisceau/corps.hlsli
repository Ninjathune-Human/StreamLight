// Corps de dessin du theme Faisceau, version sable. Ecrit UNE fois : inclus par l'effet libobs (faisceau.effect,
// langage proche du HLSL) et par la page WebGL d'outillage (tools/shaders/), qui definit quelques equivalents
// (float2 pour vec2, lerp pour mix, frac pour fract, atan2 pour atan, saturate).
//
// Reference visuelle : tools/shaders/faisceau/reference/reference.html (canvas 2D) ; les valeurs ci-dessous (couleurs,
// largeurs, ecarts, temps, camera, fond) en sont reprises. Le shader ne dessine aucun texte.
//
// Regles d'ecriture pour rester valable des deux cotes : litteraux toujours flottants (1.0, jamais 1), pas de
// tableaux, pas de constructeurs a un seul scalaire, pas d'operateur ternaire, aucun mot reserve de l'un des deux
// langages (long, smooth, pass, line, sample, half, shadow...).
//
// Tout est une fonction du temps et des entrees : aucune valeur aleatoire par image. Repere logique : 1920 x 1080
// (la hauteur de l'image vaut 1080 ; la largeur suit le canevas, centree).
//
// Cout : aucune boucle sur des centaines d'echantillons. Un ruban est une suite d'au plus 8 segments (droites et arcs
// de cercle) dont la distance est calculee en forme fermee ; les grains de sable et la brume sont des motifs de
// cellules (quelques tirages par pixel).
//
// Entrees communes : res (taille en pixels), mode (0 demarrage, 1 pause, 2 fin, 3 volet de transition), phase
// (secondes d'animation, la boucle de chaque ecran vaut 20, 24 et 16 s), tighten (0 a 1 : intensite du compte a
// rebours), sweep (-1 ou 0 a 1 : passage unique des bandes geantes), progress (-1 ou 0 a 1 : volet).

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

// Couleurs des quatre bandes : cyan, vert, jaune, rouge (strictes). Le filet est un brun tres sombre.
float3 fz_bande(float k)
{
    if (k < 0.5) { return float3(0.0, 0.7843, 1.0); }
    if (k < 1.5) { return float3(0.0941, 1.0, 0.2902); }
    if (k < 2.5) { return float3(1.0, 0.9020, 0.0); }
    return float3(1.0, 0.1216, 0.2275);
}
float3 fz_filet() { return float3(0.0510, 0.0275, 0.0118); }
float3 fz_sable() { return float3(0.8706, 0.6980, 0.4706); }

float fz_periode(float mode)
{
    if (mode < 0.5) { return 20.0; }
    if (mode < 1.5) { return 24.0; }
    return 16.0;
}

// ---------------------------------------------------------------------------------------------------------------
// Chemins : suites de segments (x0, y0, cap, longueur) et courbures (0 = droite). Les Bezier du dessin de reference
// sont approchees par des arcs (tools/shaders/faisceau/ajuster.mjs, ecart maximal 0,7 px) ; la pause et la fin sont
// exactes. Chemin 0 : debut (centre) ; 1 : debut, bande cyan ; 2 : pause ; 3 : fin.
float4 fz_g0(float i)
{
    if (i < 0.5) { return float4(-320.2, 1239.3, -0.24332, 894.0); }
    else if (i < 1.5) { return float4(538.7, 992.1, -0.31923, 672.0); }
    else if (i < 2.5) { return float4(1161.1, 740.0, -0.49010, 360.0); }
    else if (i < 3.5) { return float4(1450.3, 527.5, -0.77668, 372.0); }
    else if (i < 4.5) { return float4(1710.5, 261.7, -0.80549, 756.0); }
    return float4(0.0, 0.0, 0.0, 0.0);
}
float fz_k0(float i)
{
    if (i < 0.5) { return -0.000080; }
    else if (i < 1.5) { return -0.000194; }
    else if (i < 2.5) { return -0.000814; }
    else if (i < 3.5) { return -0.000116; }
    else if (i < 4.5) { return 0.000122; }
    return 0.0;
}

float4 fz_g1(float i)
{
    if (i < 0.5) { return float4(-345.6, 1140.6, -0.24327, 886.5); }
    else if (i < 1.5) { return float4(506.2, 895.5, -0.31847, 412.3); }
    else if (i < 2.5) { return float4(891.3, 748.7, -0.40874, 243.9); }
    else if (i < 3.5) { return float4(1088.6, 608.5, -0.89081, 229.8); }
    else if (i < 4.5) { return float4(1177.1, 399.4, -1.46357, 295.1); }
    else if (i < 5.5) { return float4(1193.4, 104.7, -1.56924, 671.9); }
    else if (i < 6.5) { return float4(1218.1, -566.6, -1.49498, 267.0); }
    return float4(0.0, 0.0, 0.0, 0.0);
}
float fz_k1(float i)
{
    if (i < 0.5) { return -0.000081; }
    else if (i < 1.5) { return -0.000207; }
    else if (i < 2.5) { return -0.001706; }
    else if (i < 3.5) { return -0.002485; }
    else if (i < 4.5) { return -0.000384; }
    else if (i < 5.5) { return 0.000104; }
    else if (i < 6.5) { return 0.000114; }
    return 0.0;
}

float4 fz_g2(float i)
{
    if (i < 0.5) { return float4(-200.0, 1057.0, -0.21677, 1599.4); }
    else if (i < 1.5) { return float4(1362.3, 713.2, -0.21642, 1362.0); }
    else if (i < 2.5) { return float4(1015.8, 487.8, 1.37008, 828.8); }
    return float4(0.0, 0.0, 0.0, 0.0);
}
float fz_k2(float i)
{
    if (i < 0.5) { return 0.000000; }
    else if (i < 1.5) { return -0.003448; }
    else if (i < 2.5) { return 0.000000; }
    return 0.0;
}

float4 fz_g3(float i)
{
    if (i < 0.5) { return float4(-300.0, 250.0, 0.00000, 1200.0); }
    else if (i < 1.5) { return float4(900.0, 250.0, 0.00000, 345.6); }
    else if (i < 2.5) { return float4(1120.0, 470.0, 1.57080, 90.0); }
    else if (i < 3.5) { return float4(1120.0, 560.0, 1.57080, 345.6); }
    else if (i < 4.5) { return float4(1340.0, 780.0, 0.00000, 140.0); }
    else if (i < 5.5) { return float4(1480.0, 780.0, 0.00000, 345.6); }
    else if (i < 6.5) { return float4(1700.0, 1000.0, 1.57080, 400.0); }
    return float4(0.0, 0.0, 0.0, 0.0);
}
float fz_k3(float i)
{
    if (i < 0.5) { return 0.000000; }
    else if (i < 1.5) { return 0.004545; }
    else if (i < 2.5) { return 0.000000; }
    else if (i < 3.5) { return -0.004545; }
    else if (i < 4.5) { return 0.000000; }
    else if (i < 5.5) { return 0.004545; }
    else if (i < 6.5) { return 0.000000; }
    return 0.0;
}


float4 fz_seg(float c, float i)
{
    if (c < 0.5) { return fz_g0(i); }
    if (c < 1.5) { return fz_g1(i); }
    if (c < 2.5) { return fz_g2(i); }
    return fz_g3(i);
}

float fz_cour(float c, float i)
{
    if (c < 0.5) { return fz_k0(i); }
    if (c < 1.5) { return fz_k1(i); }
    if (c < 2.5) { return fz_k2(i); }
    return fz_k3(i);
}

float fz_tot(float c)
{
    if (c < 0.5) { return 3054.0; }
    if (c < 1.5) { return 3006.5; }
    if (c < 2.5) { return 3790.2; }
    return 2866.8;
}

// Point le plus proche du chemin c dont l'abscisse curviligne est dans [smin, smax] : (abscisse, ecart signe, 1) ou
// (0, 0, 0) s'il n'y en a pas. Les segments sont prolonges de 4 unites pour ne laisser aucune fissure aux jointures.
float3 fz_proj(float c, float2 p, float smin, float smax)
{
    float best = 1.0e9;
    float3 res = float3(0.0, 0.0, 0.0);
    float s0 = 0.0;
    [loop] for (int i = 0; i < 8; i++)
    {
        float4 g = fz_seg(c, float(i));
        float len = g.w;
        if (len > 0.0)
        {
            float k = fz_cour(c, float(i));
            float th = g.z;
            float2 d = float2(cos(th), sin(th));
            float2 n = float2(-d.y, d.x);
            float2 v = p - g.xy;
            float s = 0.0;
            float off = 0.0;
            if (abs(k) < 0.00002)
            {
                s = dot(v, d);
                off = dot(v, n);
            }
            else
            {
                float r = 1.0 / k;
                float sg = sign(k);
                float2 w = p - (g.xy + n * r);
                float al = atan2(sg * w.x, -sg * w.y);
                float dl = (al - th) * sg;
                dl = dl - 6.2831853 * floor(dl / 6.2831853);
                if (dl > 6.2831853 - 4.0 * abs(k)) { dl = dl - 6.2831853; }
                s = dl / abs(k);
                off = sg * (abs(r) - length(w));
            }
            if (s >= -4.0 && s <= len + 4.0)
            {
                float sa = s0 + s;
                if (sa >= smin && sa <= smax && abs(off) < best)
                {
                    best = abs(off);
                    res = float3(sa, off, 1.0);
                }
            }
        }
        s0 = s0 + len;
    }
    return res;
}

// Position (x, y) et normale (nx, ny) du chemin c a l'abscisse d.
float4 fz_pos(float c, float d)
{
    float s0 = 0.0;
    float4 res = float4(0.0, 0.0, 0.0, 1.0);
    float done = 0.0;
    float dd = clamp(d, 0.0, fz_tot(c) - 0.01);
    [loop] for (int i = 0; i < 8; i++)
    {
        float4 g = fz_seg(c, float(i));
        if (g.w > 0.0 && done < 0.5 && dd <= s0 + g.w)
        {
            float k = fz_cour(c, float(i));
            float u = dd - s0;
            float th = g.z + k * u;
            float2 pos = g.xy + float2(cos(g.z), sin(g.z)) * u;
            if (abs(k) >= 0.00002)
            {
                float r = 1.0 / k;
                float2 ce = g.xy + float2(-sin(g.z), cos(g.z)) * r;
                pos = ce + float2(sin(th), -cos(th)) * r;
            }
            res = float4(pos.x, pos.y, -sin(th), cos(th));
            done = 1.0;
        }
        s0 = s0 + g.w;
    }
    return res;
}

float2 fz_vis(float4 va, float4 vb, float k)
{
    if (k < 0.5) { return va.xy; }
    if (k < 1.5) { return va.zw; }
    if (k < 2.5) { return vb.xy; }
    return vb.zw;
}

// Ondulation lente de l'ensemble du ruban, le long de la normale.
float fz_onde(float f, float tl, float T, float amp)
{
    return amp * sin(2.0 * fz_pi() * (f * 1.6 - 2.0 * tl / T)) * sin(fz_pi() * f);
}

// Voies d'un chemin dans une couche (abscisses relatives de lo a hi) : filet noir puis couleurs, composes sur col.
// Retourne (rgb, silhouette). px : largeur de l'anticrenelage (ou du flou, pour l'ombre). vflag : 1 pour les quatre
// voies cote a cote, 0 pour la voie seule d'un chemin qui lui est propre. kmin..kmax : voies tracees.
float4 fz_couche(float3 col, float2 p, float px, float c, float kmin, float kmax, float vflag, float lo, float hi,
                 float4 va, float4 vb, float tl, float tper, float larg, float ecart, float amp)
{
    float lt = fz_tot(c);
    float3 pr = fz_proj(c, p, lo * lt, hi * lt);
    if (pr.z < 0.5) { return float4(col, 0.0); }
    float f = pr.x / lt;
    float off = pr.y - fz_onde(f, tl, tper, amp);
    float pxs = px / lt;
    float pitch = larg + ecart;
    float hw = larg * 0.5;
    float hwo = hw * (1.0 + 1.2 * ecart / larg);
    float oc = 0.0;
    float sil = 0.0;
    float3 cc = float3(0.0, 0.0, 0.0);
    float cw = 0.0;
    [loop] for (int ki = 0; ki < 4; ki++)
    {
        float k = float(ki);
        if (k > kmin - 0.5 && k < kmax + 0.5)
        {
            float d = abs(off - (k - 1.5) * pitch * vflag);
            float2 v = fz_vis(va, vb, k);
            float cs = saturate(0.5 + (f - max(v.x, lo)) / pxs) * saturate(0.5 + (min(v.y, hi) - f) / pxs);
            if ((min(v.y, hi) - max(v.x, lo)) * lt < 6.0) { cs = 0.0; }
            float cb = saturate(0.5 + (hw - d) / px) * cs;
            float co = saturate(0.5 + (hwo - d) / px) * cs;
            float cl = saturate(0.5 + (hw + 0.5 * ecart - d) / px) * cs;
            oc = max(oc, co);
            sil = max(sil, cl);
            cc = cc + fz_bande(k) * cb;
            cw = cw + cb;
        }
    }
    float3 res = lerp(col, fz_filet(), oc);
    if (cw > 0.0005) { res = lerp(res, cc / cw, saturate(cw)); }
    return float4(res, sil);
}

// Ruban complet d'un ecran : (rgb, silhouette). Debut : trois voies sur le chemin 0, la voie cyan sur le chemin 1
// (elle s'en detache). Pause : un seul chemin qui se recoupe, le second passage dessine par-dessus le premier
// (passages 0 a 62 % puis 62 a 100 %). Fin : un seul chemin en escalier.
float4 fz_ruban(float3 col, float2 p, float px, float mode, float tl, float4 va, float4 vb)
{
    float tper = fz_periode(mode);
    // Deux couches au plus, decrites par des valeurs (et non par trois branches de code) : une seule copie de
    // fz_couche par appel, ce qui garde D3DCompile rapide et evite un plantage de son optimiseur.
    float c1 = 0.0;
    float kmin1 = 1.0;
    float kmax1 = 3.0;
    float vf1 = 1.0;
    float lo1 = -1.0;
    float hi1 = 2.0;
    float larg = 58.0;
    float amp = 16.0;
    float deux = 1.0;
    float c2 = 1.0;
    float kmin2 = 0.0;
    float kmax2 = 0.0;
    float vf2 = 0.0;
    float lo2 = -1.0;
    float hi2 = 2.0;
    if (mode > 0.5 && mode < 1.5)
    {
        c1 = 2.0;
        kmin1 = 0.0;
        hi1 = 0.62 + 2.0 / 3790.0;
        larg = 54.0;
        amp = 6.0;
        c2 = 2.0;
        kmax2 = 3.0;
        vf2 = 1.0;
        lo2 = 0.62;
    }
    if (mode > 1.5)
    {
        c1 = 3.0;
        kmin1 = 0.0;
        amp = 4.0;
        deux = 0.0;
    }
    float3 acc = col;
    float sil = 0.0;
    [loop] for (int ci = 0; ci < 2; ci++)
    {
        float c = c1;
        float kmin = kmin1;
        float kmax = kmax1;
        float vf = vf1;
        float lo = lo1;
        float hi = hi1;
        float on = 1.0;
        if (ci > 0)
        {
            c = c2;
            kmin = kmin2;
            kmax = kmax2;
            vf = vf2;
            lo = lo2;
            hi = hi2;
            on = deux;
        }
        if (on > 0.5)
        {
            float4 r = fz_couche(acc, p, px, c, kmin, kmax, vf, lo, hi, va, vb, tl, tper, larg, 10.0, amp);
            acc = r.xyz;
            sil = max(sil, r.w);
        }
    }
    return float4(acc, sil);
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
// Bandes geantes de la transition (et du passage du zero du compte a rebours). p : secondes depuis le depart.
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
        float ordre = 3.0;
        if (k < 0.5) { ordre = 1.0; }
        else if (k < 1.5) { ordre = 0.0; }
        else if (k < 2.5) { ordre = 2.0; }
        float r = ordre * 0.035;
        float sens = 1.0;
        if (k < 0.5) { sens = -1.0; }
        float ein = fz_ein((p - r) / 0.34);
        float eout = fz_ein((p - 0.68 - r) / 0.44);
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

// Ecran d'attente complet (opaque).
float4 fz_ecran(float2 uv, float2 res, float mode, float phase, float tighten, float sweep, float4 geo)
{
    float sc = 1080.0 / res.y;
    float2 p = float2((uv.x - 0.5) * res.x * sc + 960.0, uv.y * 1080.0);
    float T = fz_periode(mode);
    float tl = phase - T * floor(phase / T);
    float ti = saturate(tighten);

    // Fond : ciel, brume, sable porte par le vent, grain de pellicule et vignette (le ruban garde ses couleurs).
    float z = 1.0 + 0.02 * sin(2.0 * fz_pi() * tl / T);
    float3 col = fz_decor(p / z, sc / z);
    col = fz_brume(col, p, tl, T, 0.18);
    [loop] for (int ig = 0; ig < 2; ig++)
    {
        float seed = 11.0;
        float vm = 1.0;
        float poids = 1.0;
        if (ig > 0) { seed = 29.0; vm = 2.0; poids = ti; }
        if (ig == 0 || ti > 0.0)
        {
            float4 gg = fz_grains(p, tl, T, 12.0, 12.0, 10.0, 30.0, 1.6, 0.28, 0.3, seed, vm, sc);
            col = lerp(col, gg.xyz, gg.w * poids);
        }
    }
    col = fz_pellicule(col, p, phase);

    // Visibilite des bandes : elles se dessinent une a une (vert, jaune, rouge), le cyan en dernier et en sens inverse.
    float debut = 0.3;
    float fin = T - 4.2;
    float retard = 0.32;
    float gb = fz_eio((tl - debut) / 2.6);
    float ga = fz_eio((tl - fin) / 2.6);
    float yb = fz_eio((tl - debut - retard) / 2.6);
    float ya = fz_eio((tl - fin - retard) / 2.6);
    float rb = fz_eio((tl - debut - 2.0 * retard) / 2.6);
    float ra = fz_eio((tl - fin - 2.0 * retard) / 2.6);
    float bb = fz_eio((tl - debut - 4.6) / 3.25);
    float ba = fz_eio((tl - fin - 1.0) / 3.25);
    float4 va = float4(1.0 - bb, 1.0 - ba, ga, gb);
    float4 vb = float4(ya, yb, ra, rb);

    // Camera collee a la tete du ruban, puis recul ; replongee sur la queue pendant l'effacement.
    float mc = 0.0;
    float2 focus = float2(1150.0, 640.0);
    float amp = 16.0;
    if (mode > 0.5 && mode < 1.5) { mc = 2.0; focus = float2(1200.0, 600.0); amp = 6.0; }
    if (mode > 1.5) { mc = 3.0; focus = float2(1000.0, 620.0); amp = 4.0; }
    float lt = fz_tot(mc);
    float proche = fz_eio((tl - fin - 0.5) / 3.0);
    float fc = ga;
    if (tl < fin) { proche = 1.0 - fz_eio((tl - debut - 1.0) / 3.2); fc = gb; }
    float4 pc = fz_pos(mc, fc * lt);
    float oc = fz_onde(fc, tl, T, amp);
    float2 cible = float2(pc.x + pc.z * oc, pc.y + pc.w * oc);
    float zr = lerp(1.06 + 0.035 * sin(2.0 * fz_pi() * tl / T), 1.95, proche) * (1.0 + 0.06 * ti);
    float2 ancre = lerp(focus, float2(1152.0, 604.8), proche);
    float2 vise = lerp(focus, cible, proche);
    float2 pw = vise + (p - ancre) / zr;

    // Ombre portee douce, puis ruban.
    float2 ps = pw - float2(28.0, 40.0) / zr;
    [loop] for (int ip = 0; ip < 2; ip++)
    {
        float2 pp = ps;
        float ppx = 13.0 / zr;
        if (ip > 0) { pp = pw; ppx = sc / zr; }
        float4 rr = fz_ruban(col, pp, ppx, mode, tl, va, vb);
        if (ip == 0)
        {
            float so = rr.w * rr.w * (3.0 - 2.0 * rr.w);
            col = lerp(col, float3(0.0235, 0.0118, 0.0078), 0.5 * so);
        }
        else
        {
            col = rr.xyz;
        }
    }

    // Sable au premier plan et voile de poussiere sur le ruban.
    [loop] for (int ih = 0; ih < 2; ih++)
    {
        float seed = 53.0;
        float vm = 1.0;
        float poids = 1.0;
        if (ih > 0) { seed = 71.0; vm = 2.0; poids = ti; }
        if (ih == 0 || ti > 0.0)
        {
            float4 gg = fz_grains(p, tl, T, 8.0, 8.0, 30.0, 90.0, 2.2, 0.18, 0.3, seed, vm, sc);
            col = lerp(col, gg.xyz, gg.w * poids);
        }
    }
    col = fz_brume(col, p, tl * 1.5, T, 0.07);

    // Passage unique des bandes geantes au zero du compte a rebours (dessinees par fz_dessin).
    if (sweep >= 0.0)
    {
        col = lerp(col, geo.xyz, geo.w);
    }
    return float4(saturate(col), 1.0);
}

// Point d'entree : une seule copie de fz_geantes pour le volet (mode 3) et pour le passage du zero du compte a rebours
// (autres modes), ce qui garde D3DCompile rapide.
float4 fz_dessin(float2 uv, float2 res, float mode, float phase, float tighten, float sweep, float progress)
{
    float sc = 1080.0 / res.y;
    float2 pl = float2((uv.x - 0.5) * res.x * sc + 960.0, uv.y * 1080.0);
    float gp = -1.0;
    float secousse = 0.0;
    if (mode > 2.5)
    {
        gp = progress * 1.2;
        secousse = 1.0;
    }
    else
    {
        gp = sweep * 1.2;
    }
    float4 geo = float4(0.0, 0.0, 0.0, 0.0);
    if (mode > 2.5)
    {
        if (progress >= 0.0) { geo = fz_geantes(pl, gp, sc, secousse, fz_echelle(res, sc), res.x * sc); }
        return fz_volet(uv, res, progress, geo);
    }
    if (sweep >= 0.0) { geo = fz_geantes(pl, gp, sc, secousse, fz_echelle(res, sc), res.x * sc); }
    return fz_ecran(uv, res, mode, phase, tighten, sweep, geo);
}
