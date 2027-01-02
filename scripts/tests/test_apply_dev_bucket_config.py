"""Dev bucket configuration as code (uwuwu #3578 slice 2)."""

from __future__ import annotations

import json

import apply_dev_bucket_config as cfg
import pytest


class _FakeClient:
    def __init__(self, exc: BaseException | None = None) -> None:
        self.calls: list[tuple[str, dict]] = []
        self._exc = exc

    def put_bucket_cors(self, **kwargs: object) -> None:
        self.calls.append(("cors", kwargs))
        if self._exc is not None:
            raise self._exc

    def put_bucket_policy(self, **kwargs: object) -> None:
        self.calls.append(("policy", kwargs))
        if self._exc is not None:
            raise self._exc


def test_committed_configs_match_the_live_dev_rule():
    cors, policy = cfg.load_configs()
    (rule,) = cors["CORSRules"]
    assert rule["AllowedOrigins"] == ["*"]
    assert rule["AllowedMethods"] == ["GET", "HEAD"]
    assert rule["MaxAgeSeconds"] == 80000
    (statement,) = policy["Statement"]
    assert statement["Action"] == ["s3:GetObject"]
    assert statement["Resource"] == ["arn:aws:s3:::dev-origa-content/*"]


def test_apply_sends_both_payloads():
    cors, policy = cfg.load_configs()
    client = _FakeClient()

    cfg.apply_config(client, "dev-origa-content", cors, policy)

    assert [name for name, _ in client.calls] == ["cors", "policy"]
    assert json.loads(client.calls[1][1]["Policy"]) == policy


def test_apply_translates_the_admin_refusal():
    from botocore.exceptions import ClientError

    err = ClientError({"Error": {"Code": "AccessDenied"}}, "PutBucketCors")
    client = _FakeClient(err)
    cors, policy = cfg.load_configs()

    with pytest.raises(SystemExit, match="admin key"):
        cfg.apply_config(client, "dev-origa-content", cors, policy)
