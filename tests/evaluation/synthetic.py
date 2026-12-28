"""Small deterministic PDF inputs with no fonts, dates or files from the host."""


def pdf(stream, resources):
    objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        f"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Resources << {resources} >> /Contents 4 0 R >>",
        f"<< /Length {len(stream)} >>\nstream\n{stream}\nendstream",
    ]
    data = "%PDF-1.4\n"
    offsets = []
    for i, obj in enumerate(objects, 1):
        offsets.append(len(data))
        data += f"{i} 0 obj\n{obj}\nendobj\n"
    start = len(data)
    data += "xref\n0 5\n0000000000 65535 f \n"
    data += "".join(f"{offset:010} 00000 n \n" for offset in offsets)
    return (data + f"trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n").encode("ascii")


def fixtures():
    text = pdf("BT /F 14 Tf 24 245 Td (First observation) Tj "
               "0 -45 Td (Second observation) Tj ET",
               "/Font << /F << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> >>")
    # A small raster of a bar chart embedded as a grayscale inline image.
    image = bytes(30 if x % 6 < 4 and y >= 20 - x // 2 else 250
                  for y in range(24) for x in range(36))
    scan = pdf("q 270 0 0 180 15 60 cm BI /W 36 /H 24 /BPC 8 /CS /DeviceGray "
               f"/F /ASCIIHexDecode ID {image.hex()}> EI Q", "")
    return {"control": text, "scan": scan, "damaged": text[:text.index(b"2 0 obj")]}
