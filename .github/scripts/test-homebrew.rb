# Exercise the generated launcher with a temporary prefix, home and terminal.
require "tmpdir"
require "pathname"
require "pty"

class Formula
  %i[desc homepage license on_macos on_linux test].each do |name|
    define_singleton_method(name) { |*| }
  end
  attr_reader :bin, :libexec
  alias opt_libexec libexec

  def initialize(dir)
    @bin = dir / "bin"
    @libexec = dir / "libexec"
    @bin.mkdir
    @libexec.mkdir
    def @libexec.install(file)
      File.rename(file, self / file)
    end
  end
end

load File.expand_path(ARGV.fetch(0))
Dir.mktmpdir("bykit brew") do |tmp|
  Dir.chdir(tmp) do
    File.write("bykit", <<~'SH')
      #!/bin/sh
      printf '%s\n' "$*" >> "$HOME/calls"
      if [ "$1" = setup ] && [ -n "$EMPTY" ]; then echo "no installed coding agents detected" >&2; exit 2; fi
      if [ "$1" = setup ] && [ -n "$FAIL" ]; then exit 3; fi
    SH
    File.chmod(0755, "bykit")
    formula = Bykit.new(Pathname(tmp))
    formula.install
    cli = (formula.bin / "bykit").to_s
    setup = "setup --global --binary #{formula.opt_libexec}/bykit"
    env = {"HOME" => tmp, "CI" => nil, "BYKIT_NO_SETUP" => nil, "BYKIT_READ_ONLY" => nil}
    PTY.open do |_master, tty|
      run = lambda do |args, expected, extra = {}, output = tty|
        File.write("calls", "")
        ok = system(env.merge(extra), cli, *args, in: tty, out: output, err: tty)
        actual = File.readlines("calls", chomp: true)
        abort "unexpected calls #{actual.inspect}" unless ok && actual == expected
      end
      run.call(["--version"], ["--version"], {}, File::NULL)
      %w[CI BYKIT_NO_SETUP BYKIT_READ_ONLY].each do |key|
        run.call(["--version"], ["--version"], {key => "1"})
      end
      run.call(["mcp"], ["mcp"])
      run.call(%w[hook claude], ["hook claude"])
      run.call(%w[setup --global --dry-run], ["setup --global --dry-run"])
      run.call(["--version"], [setup, "--version"], {"FAIL" => "1"})
      run.call(["--version"], [setup, "--version"])
      run.call(["--version"], ["--version"])
      Dir.rmdir(".local/state/bykit/homebrew-setup")
      run.call(%w[setup --global --uninstall], ["setup --global --uninstall"])
      run.call(["--version"], ["--version"])
      Dir.rmdir(".local/state/bykit/homebrew-setup")
      run.call(["--version"], [setup, "--version"], {"EMPTY" => "1"})
      run.call(["--version"], ["--version"])
    end
  end
end
