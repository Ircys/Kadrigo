/** Agencies refuse files that look almost the same. This finds them by comparing tiny copies of the thumbnails. */
const SIDE = 32;
const SOFT = 3;
const SHIFT = 3;
/** Among 700 different photos, no two came out more alike than 0.59. */
const ALIKE = 0.65;

/** Brightness of a tiny copy, without large areas of light and shadow, which many different photos share. */
export async function lookOf(url: string) {
  const image = new Image();
  image.src = url;
  await image.decode();
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = SIDE;
  const context = canvas.getContext("2d")!;
  context.imageSmoothingQuality = "high";
  context.drawImage(image, 0, 0, SIDE, SIDE);
  const { data } = context.getImageData(0, 0, SIDE, SIDE);
  return details(Float32Array.from({ length: SIDE * SIDE }, (_, i) => 0.299 * data[4 * i] + 0.587 * data[4 * i + 1] + 0.114 * data[4 * i + 2]));
}

/** Leaves only what differs from the surroundings. */
function details(light: Float32Array) {
  return light.map((value, i) => {
    let sum = 0;
    for (let y = -SOFT; y <= SOFT; y++) {
      for (let x = -SOFT; x <= SOFT; x++) sum += light[inside(Math.floor(i / SIDE) + y) * SIDE + inside((i % SIDE) + x)];
    }
    return value - sum / (2 * SOFT + 1) ** 2;
  });
}
const inside = (value: number) => Math.min(SIDE - 1, Math.max(0, value));

/** What is known about a picture before it is compared with thousands of others. */
export type Look = { light: Float32Array; energy: Float32Array; small: Float32Array; smallEnergy: Float32Array };
const HALF = SIDE / 2;
/** Pictures that are alike stay well above it in their smaller copies too. */
const MAYBE = 0.3;

export function prepared(light: Float32Array): Look {
  const small = new Float32Array(HALF * HALF);
  light.forEach((value, i) => (small[(i >> 6) * HALF + ((i % SIDE) >> 1)] += value / 4));
  return { light, energy: energies(light, SIDE, SHIFT), small, smallEnergy: energies(small, HALF, 1) };
}

/** Whether two files look almost the same, also when one is moved a little. */
export function alike(a: Look, b: Look) {
  // Smaller copies are enough to see that most pairs have nothing in common.
  if (!some(1, 1, (dx, dy) => likeness(a.small, a.smallEnergy, b.small, b.smallEnergy, HALF, 1, dx, dy) > MAYBE)) return false;
  return some(SHIFT, 1, (dx, dy) => likeness(a.light, a.energy, b.light, b.energy, SIDE, SHIFT, dx, dy) > ALIKE);
}

function some(most: number, step: number, test: (dx: number, dy: number) => boolean) {
  for (let dy = -most; dy <= most; dy += step) {
    for (let dx = -most; dx <= most; dx += step) if (test(dx, dy)) return true;
  }
  return false;
}

/** From -1 to 1, for the parts that overlap when `a` is moved. */
function likeness(a: Float32Array, aa: Float32Array, b: Float32Array, bb: Float32Array, side: number, most: number, dx: number, dy: number) {
  let ab = 0;
  const width = side - Math.abs(dx);
  const moved = dy * side + dx;
  for (let y = Math.max(0, -dy); y < Math.min(side, side - dy); y++) {
    const from = y * side + Math.max(0, -dx);
    const end = from + width;
    let i = from;
    // Four at a time takes about half as long.
    for (; i + 3 < end; i += 4) ab += a[i + moved] * b[i] + a[i + moved + 1] * b[i + 1] + a[i + moved + 2] * b[i + 2] + a[i + moved + 3] * b[i + 3];
    for (; i < end; i++) ab += a[i + moved] * b[i];
  }
  const size = 2 * most + 1;
  return ab / Math.sqrt(aa[(dy + most) * size + dx + most] * bb[(most - dy) * size + most - dx]);
}

/** Sums of squares in the part that is left after each move. */
function energies(light: Float32Array, side: number, most: number) {
  const size = 2 * most + 1;
  return Float32Array.from({ length: size * size }, (_, at) => {
    const dx = (at % size) - most;
    const dy = Math.floor(at / size) - most;
    let sum = 1;
    for (let y = Math.max(0, dy); y < Math.min(side, side + dy); y++) {
      for (let x = Math.max(0, dx); x < Math.min(side, side + dx); x++) sum += light[y * side + x] ** 2;
    }
    return sum;
  });
}

/** Pictures of one folder. They are compared in the background, because every new one is compared with all the others. */
export class Looks {
  private worker?: Worker;
  private waiting = new Map<number, (same: number[]) => void>();

  /** Files added before that look almost the same. */
  find(id: number, light: Float32Array): Promise<number[]> {
    if (!this.worker) {
      this.worker = new Worker(new URL("./similar.worker.ts", import.meta.url), { type: "module" });
      this.worker.onmessage = ({ data }: MessageEvent<{ id: number; same: number[] }>) => {
        this.waiting.get(data.id)?.(data.same);
        this.waiting.delete(data.id);
      };
      this.worker.onerror = () => this.stop();
    }
    return new Promise((resolve) => {
      this.waiting.set(id, resolve);
      this.worker!.postMessage({ id, light });
    });
  }

  stop() {
    this.worker?.terminate();
    this.worker = undefined;
    this.waiting.forEach((resolve) => resolve([]));
    this.waiting.clear();
  }
}
