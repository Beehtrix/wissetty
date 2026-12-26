# Providers and models

Wissetty talks directly to the provider you choose. You need your own account or API key there, or a model server that you run yourself.

## Sign in and out

```bash
wissetty provider login             # choose a provider from a list
wissetty provider login anthropic   # or name it by its ID
wissetty provider list              # all providers and which ones are configured
wissetty provider logout
```

In the interactive mode and in ZSH, use `/login` and `:login`. Credentials are saved in `.credentials.json` in the data directory, readable only by you. They are not encrypted.

Depending on the provider, the login asks for an API key, opens a page in your browser or shows a code to enter there.

| Login | Provider IDs |
| --- | --- |
| Browser or device code | `claude_code`, `codex`, `github_copilot` |
| API key | `adal`, `alibaba_token_plan`, `ambient`, `anthropic`, `big_model`, `cerebras`, `deepseek`, `fireworks-ai`, `fireworks-ai-firepass`, `google_ai_studio`, `io_intelligence`, `kimi_coding`, `meta`, `modal`, `moonshot`, `neuralwatt`, `novita`, `nvidia`, `open_router`, `openai`, `opencode_go`, `opencode_zen`, `orca_router`, `requesty`, `vivgrid`, `xai`, `zai`, `zai_coding` |
| API key and settings such as an address or region | `alibaba_coding`, `anthropic_compatible`, `azure`, `bedrock`, `minimax`, `openai_compatible`, `openai_responses_compatible`, `vertex_ai`, `xiaomi_mimo` |
| Google Cloud login | `vertex_ai`, `vertex_ai_anthropic` |
| Local server, key optional | `jan_ai`, `llama_cpp`, `lm_studio`, `ollama`, `vllm` |

**Google Vertex AI.** Choose Google ADC as the login method and enter the project ID and location. Create the credentials first with the Google Cloud CLI:

```bash
gcloud auth application-default login
```

**Amazon Bedrock.** Enter the AWS region (default `us-east-1`) and either a Bedrock API key or the name of an AWS profile from your AWS configuration, including SSO profiles. For an SSO profile, run `aws sso login --profile <name>` first.

**Azure OpenAI.** Enter the resource name, the deployment name and the API version.

**Local servers.** Enter `http` or `https`, the host and the port. Leave the API key empty if the server does not need one.

## Choose a provider and model

```bash
wissetty list model
wissetty config set model anthropic <model-id>
wissetty config get model
```

`/model` in the interactive mode sets the same default. In ZSH, `:model` changes only the current session and `:config-model` the default.

`wissetty list model` shows the models of every provider you are signed in to. The lists come from the providers each time. Only when a provider answers slowly is a remembered list used, and if one provider fails, the others are still listed.

You can use other models for commit messages and command suggestions, for example a cheaper one:

```bash
wissetty config set commit <provider> <model-id>
wissetty config set suggest <provider> <model-id>
```

The reasoning effort applies to all agents. Values are `none`, `minimal`, `low`, `medium`, `high`, `xhigh` and `max`; not every model accepts all of them:

```bash
wissetty config set reasoning-effort high
```

An [agent](customization.md#define-an-agent) can have its own provider and model.

## Configure custom endpoints

For a service with an OpenAI-compatible or Anthropic-compatible API, sign in to one of these and enter the base URL:

| Provider ID | API |
| --- | --- |
| `openai_compatible` | OpenAI Chat Completions, for example `https://api.groq.com/openai/v1` |
| `openai_responses_compatible` | OpenAI Responses |
| `anthropic_compatible` | Anthropic Messages |

To keep several such services side by side, define each as a provider in the [configuration file](configuration.md#find-your-configuration):

```toml
[[providers]]
id = "groq"
url = "https://api.groq.com/openai/v1/chat/completions"
models = "https://api.groq.com/openai/v1/models"
response_type = "OpenAI"
api_key_var = "GROQ_API_KEY"
```

Then run `wissetty provider login groq`.

| Field | Meaning |
| --- | --- |
| `id` | Name of the provider. The ID of a built-in provider overrides that provider. |
| `url` | Address for requests. `{{NAME}}` is replaced by a value from `url_param_vars`. |
| `models` | Address of the model list, or the list itself: `[{ id = "my-model", context_length = 32000 }]` |
| `response_type` | API format: `OpenAI`, `OpenAIResponses`, `Anthropic`, `Bedrock`, `Google` or `OpenCode` |
| `api_key_var` | Name of the API key variable. It is read only by the one-time import described below. |
| `url_param_vars` | Values the login asks for: `[{ name = "REGION", options = ["eu", "us"] }]` |
| `custom_headers` | Extra HTTP headers |
| `auth_methods` | `["api_key"]` (default) or `["google_adc"]` |

An existing `provider.json` in the data directory is read too. Entries in the configuration file win.

## Legacy provider environment variables

Earlier versions of ForgeCode read API keys from variables such as `OPENAI_API_KEY`. Wissetty does this only once: if there is no `.credentials.json` yet, it imports the keys of all providers whose variables are set, in the shell or in a [`.env` file](configuration.md#environment-variables-and-env). After that it ignores the variables. To change a key, sign in again.

If `OPENAI_URL` is set, `OPENAI_API_KEY` is imported for the OpenAI-compatible providers instead of `openai`. `ANTHROPIC_URL` works the same way for `anthropic_compatible`.

## Diagnose authentication and model errors

- **`Provider … is not available`:** you are not signed in to the provider of your default model, or it no longer exists. Sign in, or choose another model.
- **`No default provider and model configured.`:** run `wissetty config set model <provider> <model-id>`.
- **401 or 403 from the provider:** the key is wrong, expired or has no access to the model. Run `wissetty provider login <provider>` again.
- **A new model is missing from the list:** the provider probably answered slowly and Wissetty showed the remembered list. Run `wissetty list model` again.
- **A local server does not answer:** check the scheme, host and port with `wissetty provider list`.

Wissetty repeats requests that fail with a temporary error such as 429 or 503. The [`[retry]` settings](configuration.md#toml-and-schema) control this. More help is in [Troubleshooting](troubleshooting.md#provider-and-model-failures).
