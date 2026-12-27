import { alike, prepared, type Look } from "./similar";

const looks = new Map<number, Look>();

onmessage = ({ data: { id, light } }: MessageEvent<{ id: number; light: Float32Array }>) => {
  const look = prepared(light);
  const same = [...looks].filter(([other, one]) => other !== id && alike(look, one)).map(([other]) => other);
  looks.set(id, look);
  postMessage({ id, same });
};
