# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy==2.4.3", "scipy==1.18.1"]
# ///
"""Battle royale cues. Rebuild with `uv run sound/royale.py`.

Everything here is dry and physical: handling noise, cloth, wind, distant
reports with an outdoor echo. No chimes, no sweeps that read as sci-fi.
"""

import wave

import numpy as np
from scipy.signal import resample

from synthesize import BANK, RATE, TAU, band, bend, brush, clock, delay, env, layers, ring, room, save, take, thump


def shape(x, low, high):
    """Filter a signal with the same smooth skirts as `band`."""
    f = np.fft.rfftfreq(x.size, 1 / RATE)
    mask = (1 - np.exp(-(f / low) ** 4)) * np.exp(-(f / high) ** 4)
    return np.fft.irfft(np.fft.rfft(x) * mask, n=x.size)


def loop(name, x, peak, rate=12_000):
    """Save a seamless loop. No end fade, so the seam stays continuous."""
    # FFT resampling treats the signal as periodic, so the seam survives.
    x = resample(x, x.size * rate // RATE) if rate != RATE else x
    x = x * (peak / np.abs(x).max())
    with wave.open(str(BANK / f"{name}.wav"), "wb") as out:
        out.setparams((1, 2, rate, x.size, "NONE", "not compressed"))
        out.writeframes(np.rint(32767 * x).astype("<i2").tobytes())


def markers():
    rng = np.random.default_rng(7301)
    t = clock(.14)
    # A dry tick with a little body. It must cut through gunfire without
    # sounding like a bell, so nothing here rings longer than a few ms.
    tick = band(t, rng, 1900, 6400) * env(t, .0035, .00005)
    knock = bend(t, 980, 520, .004) * env(t, .009)
    body = bend(t, 210, 120, .01) * env(t, .02)
    save("mark", np.tanh(1.1 * tick + .6 * knock + .5 * body), .32)

    # Armour: harder and brighter, a short inharmonic clink under the tick.
    clink = ring(t, [(2351, .5), (3717, .35), (5233, .2), (6890, .1)], .018)
    save("mark-armor", np.tanh(.9 * tick + .4 * knock + .55 * clink), .3)

    t = clock(.42)
    # Confirmed elimination: a muted low hit and two ticks, 70 ms apart.
    low = bend(t, 128, 46, .02) * env(t, .09)
    pad = band(t, rng, 60, 420) * env(t, .05)
    ticks = layers(t, (0, 1., np.pad(tick, (0, t.size - tick.size))),
                   (.07, .8, np.pad(tick, (0, t.size - tick.size))))
    save("elim", np.tanh(1.3 * low + .4 * pad + .55 * ticks), .46)

    t = clock(.36)
    # An armour plate gives out: a crack and a short spill of small pieces.
    crack = band(t, rng, 900, 7200) * env(t, .006, .00005)
    shards = sum(delay(ring(t, [(f, .6), (f * 1.53, .3)], .012), lag) * g
                 for f, lag, g in zip(rng.uniform(2100, 6200, 9),
                                      np.sort(rng.uniform(.008, .16, 9)),
                                      np.linspace(.8, .25, 9)))
    thud = bend(t, 170, 70, .01) * env(t, .04)
    dry = np.tanh(1.2 * crack + .5 * shards + .7 * thud)
    save("plate-break", .8 * dry + .2 * room(t, rng, dry), .44)


def struck():
    rng = np.random.default_rng(5512)
    t = clock(.3)
    # Taking a hit: a dull blow to the body and a short breath of grit.
    # Low and close so it reads as felt, not as an alarm.
    blow = bend(t, 150, 52, .012) * env(t, .05)
    flesh = band(t, rng, 90, 900) * env(t, .028, .0008)
    grit = band(t, rng, 700, 3600) * env(t, .016)
    save("struck", np.tanh(1.5 * blow + .8 * flesh + .35 * grit), .36)

    # Shielded by armour: a hard knock into a plate, a dry clack, no ring.
    knock = bend(t, 420, 190, .006) * env(t, .02)
    clack = band(t, rng, 1500, 6800) * env(t, .007, .0001)
    save("struck-armor", np.tanh(.9 * blow + 1.1 * knock + .8 * clack + .3 * grit), .36)


def outdoors(t, rng, dry, lags):
    """Slapback from far walls and hills: each echo later, darker and softer."""
    out = dry.copy()
    for i, (lag, level) in enumerate(lags):
        out += level * shape(delay(dry, lag), 60, 2400 / (1 + i))
    tail = band(t, rng, 50, 650) * env(t, .55, .08)
    wet = np.fft.irfft(np.fft.rfft(dry, t.size * 2) * np.fft.rfft(tail, t.size * 2))[:t.size]
    return out + .35 * wet * np.linalg.norm(dry) / np.linalg.norm(wet)


def distant():
    rng = np.random.default_rng(1844)
    t = clock(1.7)

    def report(seed):
        r = np.random.default_rng(seed)
        crack = shape(band(t, r, 200, 3600) * env(t, .008, .0002), 90, 1500)
        boom = bend(t, r.uniform(100, 125), 44, .03) * env(t, .13, .002)
        return 1.2 * crack + 1.4 * boom

    lags = [(.21, .42), (.46, .26), (.83, .14)]
    # The filters wrap; open each cue from silence so it never clicks in.
    rise = np.minimum(np.arange(t.size) / 96, 1)
    one = outdoors(t, rng, np.tanh(report(5)), lags)
    save("distant", one * rise, .5)
    volley = layers(t, (0, 1., report(6)), (.1, .85, report(7)), (.19, .9, report(8)),
                    (.31, .7, report(9)))
    save("volley", outdoors(t, rng, np.tanh(volley), lags) * rise, .5)


def guns():
    """Close gunshots in layers: the action, the report, the body, the field.

    Each keeps a trace of its arsenal piece (an arc's crackle, a flare's
    hiss, a prism's glassy edge) under a grounded, weighty report.
    """
    rng = np.random.default_rng(6060)

    def shot(seconds, *, crack, low, decay, hz, weight, mech, tail, lags, extra=None):
        t = clock(seconds)
        pad = lambda x: np.pad(x, (0, max(0, t.size - x.size)))[:t.size]
        # Muzzle: a very short broadband snap, then the crack band.
        snap = band(t, rng, 1800, 12000) * env(t, .0025, .00004)
        report = band(t, rng, crack[0], crack[1]) * env(t, .012, .0001)
        # Body: the pressure wave felt in the chest, pitched by the gun.
        body = bend(t, hz, low, .012) * env(t, decay, .0004)
        punch = band(t, rng, 60, 700) * env(t, decay * .7, .0003)
        dry = np.tanh(1.2 * snap + .9 * report + weight * (body + .6 * punch))
        dry += mech * pad(take("latch", 1.35, low=900))[:t.size] * .5
        if extra is not None:
            dry += extra(t)
        field = outdoors(t, rng, dry, lags)
        return dry + tail * (field - dry)

    near = [(.13, .3), (.29, .17), (.52, .09)]
    wide = [(.17, .36), (.38, .2), (.7, .11)]
    rise = lambda x: x * np.minimum(np.arange(x.size) / 24, 1)

    # Sidearm on full auto: light, quick, a bright crack and a short field.
    save("gun-0", rise(shot(.7, crack=(900, 7000), low=90, decay=.03, hz=260, weight=1.,
                            mech=.5, tail=.55, lags=near)), .6)
    # Carbine with an arc trace: a fuller crack and a thin electric fizz.
    fizz = lambda t: .22 * band(t, rng, 2500, 9000) * np.abs(band(t, rng, 40, 300)) * env(t, .05, .002)
    save("gun-1", rise(shot(.95, crack=(700, 6200), low=70, decay=.045, hz=230, weight=1.2,
                            mech=.35, tail=.7, lags=wide, extra=fizz)), .62)
    # Flare launcher: a deep pop, propellant hiss, a heavy field.
    hiss = lambda t: .35 * band(t, rng, 1500, 7000) * env(t, .12, .01)
    save("gun-2", rise(shot(1.1, crack=(300, 3200), low=50, decay=.08, hz=170, weight=1.5,
                            mech=.25, tail=.8, lags=wide, extra=hiss)), .64)
    # Prism marksman rifle: the hardest crack, a glassy edge, a long field.
    glass = lambda t: .18 * ring(t, [(3190, .5), (4410, .35), (6130, .2)], .03)
    save("gun-3", rise(shot(1.2, crack=(1100, 9000), low=60, decay=.05, hz=240, weight=1.25,
                            mech=.3, tail=.9, lags=wide, extra=glass)), .64)
    # Pulse rifle: two quick reports on one pull.
    one = shot(.85, crack=(800, 6800), low=80, decay=.03, hz=250, weight=1.,
               mech=.0, tail=.6, lags=near)
    save("gun-4", rise(one + .7 * delay(one, .055)), .6)
    # Ember shotgun: a wide, low blast with a spray of pellets in it.
    spray = lambda t: .3 * sum(delay(band(t, rng, 1400, 7500) * env(t, .004), lag)
                               for lag in rng.uniform(.001, .012, 9))
    save("gun-5", rise(shot(1.1, crack=(400, 4200), low=48, decay=.09, hz=190, weight=1.7,
                            mech=.4, tail=.8, lags=wide, extra=spray)), .66)
    # Breacher: the heaviest blast, a ground shock, a long roll.
    shock = lambda t: .5 * bend(t, 70, 32, .05) * env(t, .2, .004)
    save("gun-7", rise(shot(1.4, crack=(300, 3600), low=42, decay=.11, hz=150, weight=1.8,
                            mech=.2, tail=.9, lags=wide, extra=shock)), .66)


def ring_cues():
    rng = np.random.default_rng(5512)
    t = clock(2.4)
    # The ring starts to move: a surge of water-weight under a low double
    # pulse. It swells, peaks near 1.1 s and drains away. No pitch to sing.
    swell = np.minimum(t / 1.1, 1) ** 2 * np.exp(-np.maximum(t - 1.1, 0) / .45)
    surge = band(t, rng, 32, 240) * swell
    centre = 300 * (6 ** np.minimum(t / 1.3, 1))
    rush = np.zeros_like(t)
    for k, (lo, hi) in enumerate(zip(centre[::4800], centre[::4800] * 2.2)):
        seg = slice(k * 4800, (k + 1) * 4800)
        part = band(t, rng, lo, hi)
        rush[seg] = part[seg]
    rush = shape(rush, 120, 5000) * swell
    pulse = layers(t, (0, 1., bend(t, 74, 52, .05) * env(t, .32, .01)),
                   (.56, .8, bend(t, 70, 50, .05) * env(t, .36, .01)))
    save("zone", np.tanh(1.5 * surge + .45 * rush + 1.1 * pulse), .62)

    t = clock(6)
    # Outside the ring: a steady hiss with grit and a slow throb. All
    # modulation completes whole cycles so the loop has no seam.
    def osc(cycles, phase=0.):
        return np.sin(TAU * cycles * t / 6 + phase)

    hiss = band(t, rng, 1500, 6200) * (.55 + .2 * osc(7) + .1 * osc(17, 1.))
    grit = np.abs(band(t, rng, 20, 90)) * band(t, rng, 2400, 8000)
    throb = band(t, rng, 40, 160) * (.6 + .4 * osc(12))
    loop("burn", hiss + .5 * grit + .9 * throb, .3)


def flight():
    rng = np.random.default_rng(9077)
    t = clock(8)

    def osc(cycles, phase=0.):
        return np.sin(TAU * cycles * t / 8 + phase)

    # The carrier: a slow four-blade drone, its gearbox, and the wind past
    # the rail. 38 Hz and every modulation finish whole cycles in 8 s.
    blades = (.55 + .45 * osc(76)) ** 2
    drone = sum(g * osc(38 * 8 * n) for n, g in [(1, 1.), (2, .55), (3, .32), (5, .14)])
    gears = .12 * osc(412 * 8) * (.7 + .3 * osc(3))
    wind = band(t, rng, 120, 950) * (.5 + .15 * osc(2) + .1 * osc(5, 2.))
    loop("carrier", drone * (.6 + .4 * blades) + gears + 1.1 * wind, .3)

    t = clock(4)

    def osc4(cycles, phase=0.):
        return np.sin(TAU * cycles * t / 4 + phase)

    # Freefall: a broad rush with a quick flutter at the ears.
    rush = band(t, rng, 220, 2800) * (.75 + .12 * osc4(26) + .08 * osc4(43, 1.))
    low = band(t, rng, 35, 210) * (.8 + .2 * osc4(3))
    loop("freefall", rush + .8 * low, .34)

    t = clock(.8)
    # Leaving the rail: a short whoosh past the hull.
    whoosh = band(t, rng, 260, 3200) * env(t, .16, .12)
    swoop = shape(band(t, rng, 600, 1400) * env(t, .09, .05), 300, 2000)
    save("leap", np.tanh(1.4 * whoosh + .5 * swoop), .42)

    t = clock(.9)
    # The canopy opens: a hard cloth snap, a flutter that settles, a tug.
    snap = band(t, rng, 300, 4200) * env(t, .018, .0015)
    flutter = band(t, rng, 150, 1300) * (.5 + .5 * np.sin(TAU * 24 * t)) ** 2 * env(t, .22, .02)
    tug = bend(t, 140, 60, .02) * env(t, .06)
    save("canopy", np.tanh(1.6 * snap + .9 * flutter + .8 * tug), .5)


def handling():
    rng = np.random.default_rng(2290)
    t = clock(.5)

    def finish(name, dry, peak):
        dry = np.tanh(dry)
        save(name, .82 * dry + .18 * room(t, rng, dry), peak)

    pad = lambda x: np.pad(x, (0, max(0, t.size - x.size)))[:t.size]
    # Weapon: lift it, seat a part, a last tap of the hand on the stock.
    finish("take-gun", layers(t, (0, .09, pad(brush(rng, .14, .3))),
                              (.03, 1.1, pad(take("latch", .9))),
                              (.11, .9, pad(take("lock", 1.05))),
                              (.12, .5, pad(thump(1.1)))), .5)
    # Ammunition: a box shaken once and a lid closing.
    finish("take-ammo", layers(t, (0, .6, pad(take("rattle", 1.15, low=420))),
                               (.09, .7, pad(take("snap", .85, high=5200)))), .44)
    # Armour: a plate set against the body and strapped.
    finish("take-armor", layers(t, (0, 1., pad(thump(.78))),
                                (.02, .8, pad(take("catch", .7))),
                                (.1, .45, pad(take("scuff", .8)))), .5)
    # Supplies: soft pouch handling.
    finish("take-heal", layers(t, (0, .12, pad(brush(rng, .2, .2))),
                               (.08, .5, pad(take("snap", 1.25, high=4200)))), .34)

    t = clock(1.1)
    # Using a kit: a zip, a wrapper torn, a short spray.
    zip_ = band(t, rng, 2200, 7600) * (np.sin(TAU * (55 * t + 40 * t * t)) > .2) * env(t, .12, .01)
    tear = np.abs(band(t, rng, 30, 160)) * band(t, rng, 900, 5200) * env(t, .08, .004)
    spray = band(t, rng, 3200, 9800) * env(t, .16, .03)
    dry = layers(t, (0, .7, zip_), (.32, .9, tear), (.55, .5, spray))
    dry = np.tanh(dry)
    save("heal", .85 * dry + .15 * room(t, rng, dry), .38)


if __name__ == "__main__":
    markers()
    struck()
    guns()
    distant()
    ring_cues()
    flight()
    handling()
