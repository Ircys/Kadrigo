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

/** Whether two files look almost the same, also when one is moved a little. */
export function alike(a: Float32Array, b: Float32Array) {
  // A few places are enough to see that most pairs have nothing in common.
  if (Math.max(...[-2, 0, 2].flatMap((dy) => [-2, 0, 2].map((dx) => likeness(a, b, dx, dy)))) < ALIKE / 3) return false;
  for (let dy = -SHIFT; dy <= SHIFT; dy++) {
    for (let dx = -SHIFT; dx <= SHIFT; dx++) if (likeness(a, b, dx, dy) > ALIKE) return true;
  }
  return false;
}

/** From -1 to 1, for the parts that overlap when `a` is moved. */
function likeness(a: Float32Array, b: Float32Array, dx: number, dy: number) {
  let [aa, bb, ab] = [1, 1, 0];
  for (let y = Math.max(0, -dy); y < Math.min(SIDE, SIDE - dy); y++) {
    for (let x = Math.max(0, -dx); x < Math.min(SIDE, SIDE - dx); x++) {
      const [p, q] = [a[(y + dy) * SIDE + x + dx], b[y * SIDE + x]];
      aa += p * p;
      bb += q * q;
      ab += p * q;
    }
  }
  return ab / Math.sqrt(aa * bb);
}
