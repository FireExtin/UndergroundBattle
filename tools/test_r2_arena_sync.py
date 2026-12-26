import hashlib
import hmac
import io
import os
import runpy
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

sync = runpy.run_path(str(Path(__file__).with_name("r2-arena-sync.py")))


def response(data, status=200, remaining=0):
    stream = io.BytesIO(data)
    stream.status = status
    stream.length = remaining
    return stream


class SyncTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.dest = Path(temp.name)
        self.secret = os.urandom(32).hex()
        self.access = os.urandom(16).hex()
        env = self.dest / ".env"
        env.write_text(f"R2_ENDPOINT=https://storage.invalid\nR2_BUCKET=arena\n"
                       f"R2_ACCESS_KEY_ID={self.access}\nR2_SECRET_ACCESS_KEY='{self.secret}'\n")
        with patch.dict(os.environ, clear=True):
            self.r2 = sync["R2"](sync["settings"](env))
        self.http = self.enterContext(patch("http.client.HTTPSConnection")).return_value

    def test_signed_conditional_put(self):
        path = self.dest / "data"
        path.write_bytes(b"game")
        self.http.getresponse.return_value = response(b"", 412)
        self.r2.push(path, "a b/c+")
        args, kwargs = self.http.request.call_args
        self.assertEqual(args, ("PUT", "/arena/a%20b/c%2B"))
        headers = kwargs["headers"]
        now = headers["x-amz-date"]
        scope = f"{now[:8]}/auto/s3/aws4_request"
        digest = hashlib.sha256(b"game").hexdigest()
        signed = "content-length;host;if-none-match;x-amz-content-sha256;x-amz-date"
        request = (f"PUT\n/arena/a%20b/c%2B\n\ncontent-length:4\nhost:storage.invalid\n"
                   f"if-none-match:*\nx-amz-content-sha256:{digest}\nx-amz-date:{now}\n\n{signed}\n{digest}")
        value = f"AWS4-HMAC-SHA256\n{now}\n{scope}\n{hashlib.sha256(request.encode()).hexdigest()}"
        key = b"AWS4" + self.secret.encode()
        for part in [now[:8].encode(), b"auto", b"s3", b"aws4_request", value.encode()]:
            key = hmac.digest(key, part, "sha256")
        self.assertEqual(headers["Authorization"],
                         f"AWS4-HMAC-SHA256 Credential={self.access}/{scope}, SignedHeaders={signed}, Signature={key.hex()}")

    def test_pages_skip_existing_and_escape_keys(self):
        (self.dest / "old").write_bytes(b"keep")
        self.http.getresponse.side_effect = [
            response(b'<ListBucketResult xmlns="urn:s3"><Contents><Key>old</Key></Contents>'
                     b'<NextContinuationToken>a+/=</NextContinuationToken></ListBucketResult>'),
            response(b'<ListBucketResult><Contents><Key>a b/c</Key></Contents></ListBucketResult>'),
            response(b"new"),
        ]
        self.r2.pull("", self.dest)
        self.assertEqual((self.dest / "old").read_bytes(), b"keep")
        self.assertEqual((self.dest / "a b/c").read_bytes(), b"new")
        self.assertEqual([c.args[1] for c in self.http.request.call_args_list], [
            "/arena?list-type=2&prefix=", "/arena?continuation-token=a%2B%2F%3D&list-type=2&prefix=",
            "/arena/a%20b/c",
        ])

    def test_unsafe_or_interrupted_download_does_not_leave_a_file(self):
        with patch.object(self.r2, "keys", return_value=["../outside"]), self.assertRaises(ValueError):
            self.r2.pull("", self.dest)
        self.http.getresponse.return_value = response(b"partial", remaining=5)
        with patch.object(self.r2, "keys", return_value=["data"]), self.assertRaises(OSError):
            self.r2.pull("", self.dest)
        self.assertFalse((self.dest / "data").exists())


if __name__ == "__main__":
    unittest.main()
