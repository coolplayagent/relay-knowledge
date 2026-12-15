"""Exercise tag and manual release inputs without credentials or network access."""

import unittest

from check_release_inputs import release_inputs


class ReleaseInputsTest(unittest.TestCase):
    def setUp(self):
        self.package = {"name": "example", "version": "2.0.0"}
        self.tag = {
            "GITHUB_EVENT_NAME": "push",
            "GITHUB_REF_TYPE": "tag",
            "GITHUB_REF_NAME": "v2.0.0",
        }

    def test_only_a_stable_tag_publishes_a_crate(self):
        for version in ("2.0.0", "2.0.0-rc.1"):
            package = dict(self.package, version=version)
            for prefix in ("", "v"):
                tag = prefix + version
                for event in ("push", "workflow_dispatch"):
                    with self.subTest(event=event, tag=tag):
                        env = dict(
                            self.tag,
                            GITHUB_EVENT_NAME=event,
                            GITHUB_REF_NAME=tag if event == "push" else "main",
                            DRY_RUN_TAG=tag if event == "workflow_dispatch" else "",
                        )
                        outputs = release_inputs(env, package, [package])
                        self.assertEqual(outputs["tag"], tag)
                        self.assertEqual(outputs["version"], version)
                        self.assertEqual(outputs["prerelease"], str("-" in tag).lower())
                        self.assertEqual(
                            outputs["publish_crate"],
                            str(event == "push" and version == "2.0.0").lower(),
                        )

    def test_missing_duplicate_external_and_stale_lock_entries_fail(self):
        external = dict(self.package, source="registry+example")
        stale = dict(self.package, version="1.0.0")
        for entries in ([], [self.package] * 2, [external], [stale]):
            with (
                self.subTest(entries=entries),
                self.assertRaisesRegex(ValueError, "Cargo.lock"),
            ):
                release_inputs(self.tag, self.package, entries)
        result = release_inputs(self.tag, self.package, [external, self.package])
        self.assertEqual(result["version"], "2.0.0")

    def test_unexpected_refs_and_unsafe_inputs_fail_before_outputs(self):
        for env in (
            dict(self.tag, GITHUB_EVENT_NAME="pull_request"),
            dict(self.tag, GITHUB_REF_TYPE="branch"),
            dict(self.tag, GITHUB_REF_NAME="v2.0.1"),
            dict(self.tag, GITHUB_EVENT_NAME="workflow_dispatch", DRY_RUN_TAG=""),
            dict(self.tag, GITHUB_REF_NAME="v2.0.0\npublish_crate=true"),
            dict(
                self.tag,
                GITHUB_EVENT_NAME="workflow_dispatch",
                DRY_RUN_TAG='v2.0.0"$(false)',
            ),
        ):
            with self.subTest(env=env), self.assertRaises(ValueError):
                release_inputs(env, self.package, [self.package])
