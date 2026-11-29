"""Boundary cases for list completeness and direct GitLab membership."""

import unittest
from unittest.mock import Mock, patch

import gitlab
from seikika_connector import ConnectorError


class GitLabTest(unittest.TestCase):
    def setUp(self):
        self.source = gitlab.GitLab({"url": "http://127.0.0.1:1", "group": "acme/eng"})

    def test_projects_read_until_short_page_with_encoded_group_and_filters(self):
        projects = [
            {
                "id": i,
                "name": str(i),
                "path_with_namespace": f"acme/eng/payments/runtime/{i}",
                "web_url": f"/{i}",
            }
            for i in range(101)
        ]
        self.source.get = Mock(side_effect=[projects[:100], projects[100:]])
        result = dict(self.source.projects())
        self.assertEqual(len(result), 101)
        self.assertEqual(result["gitlab:project/100"]["default_branch"], None)
        self.assertEqual(result["gitlab:project/0"]["archived"], False)
        self.assertEqual(result["gitlab:project/0"]["namespace"], "acme/eng/payments/runtime")
        prefix = "/groups/acme%2Feng/projects?include_subgroups=true&archived=false&per_page=100&page="
        self.assertEqual(
            [call.args[0] for call in self.source.get.call_args_list],
            [prefix + "1", prefix + "2"],
        )

    def test_missing_page_is_a_failed_read(self):
        for response in (None, {}):
            with self.subTest(response=response):
                self.source.get = Mock(return_value=response)
                with self.assertRaises(ConnectorError) as caught:
                    list(self.source.projects())
                self.assertEqual(caught.exception.code, "upstream")

    def test_full_final_page_does_not_mark_a_truncated_snapshot_complete(self):
        self.source.get = Mock(return_value=list(range(100)))
        with (
            patch.object(gitlab, "MAX_PAGES", 1),
            self.assertRaises(ConnectorError) as caught,
        ):
            list(self.source.pages("/test"))
        self.assertEqual(caught.exception.code, "limit")

    def test_active_direct_members_and_min_access(self):
        self.source.get = Mock(
            return_value=[
                {"username": "bob", "access_level": 30, "state": "active"},
                {"username": "ann", "access_level": 40},
                {"username": "guest", "access_level": 10},
                {"username": "blocked", "access_level": 50, "state": "blocked"},
            ]
        )
        data = self.source.group_data({"name": "Eng", "full_path": "acme/eng"})
        self.assertEqual(
            data,
            {
                "name": "Eng",
                "slug": "acme/eng",
                "parent": "acme",
                "members": ["ann", "bob"],
                "access": {"bob": 30, "ann": 40, "guest": 10},
            },
        )
        self.source.get.assert_called_once_with(
            "/groups/acme%2Feng/members?per_page=100&page=1"
        )


if __name__ == "__main__":
    unittest.main()
