// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// A C interface to NAM's C++ core (vendor/nam, MIT) for crates/amp/src/nam_core.rs.
//
// The model is loaded from the .nam file's JSON text, checked to be mono in and out, and reset
// for the sample rate and the largest block it will see, which allocates its buffers and
// prewarms it. Processing converts between our f32 samples and NAM_SAMPLE (double, the
// configuration NAM core and its plugin are built and tested with) in buffers allocated at
// load. No C++ exception crosses into Rust: loading catches them and reports the message.

#include <algorithm>
#include <cstddef>
#include <cstring>
#include <exception>
#include <memory>
#include <string>
#include <vector>

#include "NAM/activations.h"
#include "NAM/dsp.h"
#include "NAM/get_dsp.h"

namespace
{
struct Model
{
  std::unique_ptr<nam::DSP> dsp;
  std::vector<NAM_SAMPLE> input;
  std::vector<NAM_SAMPLE> output;
  int max_block = 0;
};

void write_error(char* error, std::size_t error_len, const std::string& message)
{
  if (error == nullptr || error_len == 0)
    return;
  const std::size_t n = std::min(message.size(), error_len - 1);
  std::memcpy(error, message.data(), n);
  error[n] = '\0';
}
} // namespace

extern "C" {

// Loads a model from `json_len` bytes of .nam JSON. Returns null on failure, with a message in
// `error` (NUL-terminated, cut to `error_len`). Switches NAM core to its fast tanh, as the NAM
// plugin does: the setting is global to the process.
void* taktloft_nam_load(const char* json, std::size_t json_len, double sample_rate, int max_block, char* error,
                        std::size_t error_len)
{
  try
  {
    nam::activations::Activation::enable_fast_tanh();
    const nlohmann::json config = nlohmann::json::parse(json, json + json_len);
    auto model = std::make_unique<Model>();
    model->dsp = nam::get_dsp(config);
    if (!model->dsp)
    {
      write_error(error, error_len, "NAM core could not build this model");
      return nullptr;
    }
    if (model->dsp->NumInputChannels() != 1 || model->dsp->NumOutputChannels() != 1)
    {
      write_error(error, error_len, "only models with one input and one output channel are supported");
      return nullptr;
    }
    model->max_block = std::max(1, max_block);
    model->input.assign(model->max_block, 0.0);
    model->output.assign(model->max_block, 0.0);
    model->dsp->Reset(sample_rate, model->max_block);
    return model.release();
  }
  catch (const std::exception& e)
  {
    write_error(error, error_len, e.what());
  }
  catch (...)
  {
    write_error(error, error_len, "unknown C++ exception while loading the model");
  }
  return nullptr;
}

// Processes `frames` samples of `io` in place; `frames` must not exceed the load's max_block.
void taktloft_nam_process(void* handle, float* io, int frames)
{
  auto* model = static_cast<Model*>(handle);
  frames = std::min(frames, model->max_block);
  for (int i = 0; i < frames; i++)
    model->input[i] = static_cast<NAM_SAMPLE>(io[i]);
  NAM_SAMPLE* input = model->input.data();
  NAM_SAMPLE* output = model->output.data();
  try
  {
    model->dsp->process(&input, &output, frames);
  }
  catch (...)
  {
    // Not expected; but an exception must not unwind into Rust. Output silence instead.
    std::fill(model->output.begin(), model->output.begin() + frames, 0.0);
  }
  for (int i = 0; i < frames; i++)
    io[i] = static_cast<float>(model->output[i]);
}

void taktloft_nam_free(void* handle)
{
  delete static_cast<Model*>(handle);
}

} // extern "C"
