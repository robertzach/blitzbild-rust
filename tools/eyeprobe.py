"""Fehlersuche Augenmodell mit onnxruntime (nur CI): Graph und Ausgaben für Augenausschnitte."""
import sys
import numpy as np
import onnx
import onnxruntime as ort
from PIL import Image

model_path, image_path = sys.argv[1], sys.argv[2]
coords = [float(v) for v in sys.argv[3:]]
m = onnx.load(model_path)
print("ops:", [n.op_type for n in m.graph.node])
for i in m.graph.initializer[:3]:
    print("init", i.name, list(i.dims))
sess = ort.InferenceSession(model_path)
img = Image.open(image_path).convert("RGB")
W, H = img.size
for ex, ey in zip(coords[::2], coords[1::2]):
    for side in (24, 40):
        x, y = int(ex * W - side / 2), int(ey * H - side / 2)
        p = np.asarray(img.crop((x, y, x + side, y + side)).resize((32, 32), Image.BILINEAR)).astype(np.float32)
        bgr = p[:, :, ::-1].transpose(2, 0, 1)[None]
        for label, t in [("raw", bgr), ("(v-127)/255", (bgr - 127) / 255), ("v/255", bgr / 255)]:
            out = sess.run(None, {sess.get_inputs()[0].name: np.ascontiguousarray(t)})
            print(f"ort eye {ex} side {side} {label}: {out[0].ravel()}")
