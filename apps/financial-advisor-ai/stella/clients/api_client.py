import requests
import os
from typing import Dict, Any, Optional


def token_from_context(tool_context: Optional[Any]) -> Optional[str]:
    if tool_context is None:
        return None
    state = getattr(tool_context, "state", None)
    if state is None or not hasattr(state, "get"):
        return None
    token = state.get("token")
    return token or None


class OrcaApiClient:
    def __init__(self, token: Optional[str] = None):
        self.api_url = os.getenv("ORCA_API_URL", "http://127.0.0.1:3001/")
        if not self.api_url.endswith("/"):
            self.api_url += "/"
        self.api_key = token or os.getenv("ORCA_API_KEY", "")

        if not self.api_key:
            raise ValueError(
                "API key not configured. Please set ORCA_API_KEY environment variable."
            )

        self.headers = {
            "Content-Type": "application/json",
            "Authorization": f"Bearer {self.api_key}",
        }

    def make_request(
        self,
        method: str,
        endpoint: str,
        data: Optional[Dict[str, Any]] = None,
        params: Optional[Dict[str, Any]] = None,
        additional_headers: Optional[Dict[str, str]] = None,
    ) -> requests.Response:
        url = f"{self.api_url}{endpoint}"
        headers = self.headers.copy()

        if additional_headers:
            headers.update(additional_headers)

        return requests.request(
            method=method, url=url, json=data, params=params, headers=headers
        )
