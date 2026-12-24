# Camera movement of a clip in 4K pixels: how far it goes, and how much it trembles.
import subprocess, sys, numpy as np
def frames(p, vertical):
    w, h = (270, 480) if vertical else (480, 270)
    d = subprocess.run(['ffmpeg', '-v', 'error', '-t', '6', '-i', p, '-vf', f'scale={w}:{h}:flags=area,format=gray', '-f', 'rawvideo', '-'], capture_output=True).stdout
    return np.frombuffer(d, np.uint8).reshape(-1, h, w).astype(np.float32)
def shift(a, b):
    w = np.outer(np.hanning(a.shape[0]), np.hanning(a.shape[1]))
    R = np.fft.rfft2((a - a.mean()) * w) * np.conj(np.fft.rfft2((b - b.mean()) * w))
    r = np.fft.irfft2(R / (np.abs(R) + 1e-6), s=a.shape); y, x = np.unravel_index(r.argmax(), r.shape)
    def sub(v, i, n):
        l, c, rr = v[(i - 1) % n], v[i], v[(i + 1) % n]; d = l - 2 * c + rr
        return i + (0.5 * (l - rr) / d if d else 0)
    yy, xx = sub(r[:, x], y, a.shape[0]), sub(r[y, :], x, a.shape[1])
    return (xx - a.shape[1] * (xx > a.shape[1] / 2)) * 8, (yy - a.shape[0] * (yy > a.shape[0] / 2)) * 8
for p in sys.argv[1:]:
    s = subprocess.run(['ffprobe', '-v', 'error', '-select_streams', 'v', '-show_entries', 'stream=width,height', '-of', 'csv=p=0', p], capture_output=True, text=True).stdout.strip().split(',')
    f = frames(p, int(s[1]) > int(s[0]))
    v = np.array([shift(f[i], f[i - 1]) for i in range(1, len(f))])
    j = np.diff(v, axis=0)
    print(f'RESULT {p} {"x".join(s)} {len(f)} frames, speed {np.median(np.abs(v)):.2f}, tremble median {np.median(np.abs(j)):.2f} rms {np.sqrt((j**2).mean()):.2f}')
