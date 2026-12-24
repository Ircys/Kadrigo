import type { Info, Kind } from "./api";

/** Frame rates that both agencies take. Shutterstock also takes 48. */
const RATES = [23.976, 24, 25, 29.97, 30, 50, 59.94, 60];
const MB = 1e6;

/**
 * What would get the file rejected before anyone looks at it.
 * From the requirements published by Adobe Stock and Shutterstock, December 2026.
 * `fixed`: the copy will be converted, see crates/core/src/convert.rs.
 */
export function agencyLimits(info: Info, kind: Kind, size: number, name: string, fixed: boolean): string[] {
  const { width, height, duration, fps, codec, profile } = info;
  const found: string[] = [];
  if (kind === "photo") {
    const pixels = (width * height) / 1e6;
    if (pixels < 4) found.push(`Too small for Adobe Stock and Shutterstock: ${pixels.toFixed(1)} MP, at least 4 MP needed`);
    if (pixels > 100) found.push(`Too large for Adobe Stock: ${pixels.toFixed(0)} MP, up to 100 MP allowed`);
    if (fixed) return found;
    if (/\.tiff?$/i.test(name)) found.push("Adobe Stock takes only JPEG photos");
    else if (size > 50 * MB) found.push("Too big for Adobe Stock (up to 45 MB) and Shutterstock (up to 50 MB)");
    else if (size > 45 * MB) found.push("Too big for Adobe Stock: up to 45 MB allowed");
    if (profile && (!/srgb/i.test(profile) || /p3/i.test(profile))) found.push(`Agencies want sRGB colors, this photo uses ${profile}`);
    return found;
  }
  if (duration < 5) found.push(`Too short for Adobe Stock and Shutterstock: ${duration.toFixed(1)} s, at least 5 s needed`);
  // Containers round the length up by a frame or two.
  if (duration > 60.1) found.push(`Too long for Adobe Stock and Shutterstock: ${duration.toFixed(1)} s, up to 60 s allowed`);
  const [long, brief] = [Math.max(width, height), Math.min(width, height)];
  if (long < 1280 || brief < 720) found.push(`Too small for Adobe Stock and Shutterstock: ${width} × ${height}`);
  else if (brief < 1080 && long < 1920) found.push(`Too small for Adobe Stock: ${width} × ${height}, at least Full HD needed`);
  if (fps && !RATES.some((rate) => Math.abs(rate - fps) < (fixed ? fps * 0.005 : 0.02))) {
    const only = Math.abs(fps - 48) < 0.02 ? "Adobe Stock does" : "Adobe Stock and Shutterstock do";
    found.push(`${only} not take ${Number(fps.toFixed(2))} fps`);
  }
  if (fixed) return found;
  if (/^(hvc1|hev1|dvh)/.test(codec)) found.push("H.265 is not on Adobe Stock's list, and Shutterstock advises against it. H.264 is safer");
  if (size > 3900 * MB) found.push("Too big for Adobe Stock: up to 3.9 GB allowed");
  return found;
}
