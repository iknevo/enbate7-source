{
  description = "Enbate7 – Egyptian Arabic dictation that types clean English";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-26.11";

  outputs =
    { self, nixpkgs }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
      ];
      forAllSystems = f: nixpkgs.lib.genAttrs systems (system: f (import nixpkgs { inherit system; }));

      version = (builtins.fromTOML (builtins.readFile ./Cargo.toml)).package.version;

      # llama.cpp's own build, which runs Gemma 4. Other Linux systems download
      # it in the app (src/dictation/local_model/files.rs), but NixOS can't
      # start it as it comes.
      engineVersion = "b13852";
      engineBuilds = {
        x86_64-linux = {
          name = "ubuntu-vulkan-x64";
          hash = "sha256-cIvmPAfyJNkWdT7Z+7Lo+0f3lZqCrUIsUCkNuvyr1U8=";
        };
        aarch64-linux = {
          name = "ubuntu-vulkan-arm64";
          hash = "sha256-/hclK0pVwdsckuyo10jGHWgeSaG3UvJj2eQ0FcvWKpE=";
        };
      };
      mkEngine =
        pkgs:
        let
          build = engineBuilds.${pkgs.stdenv.hostPlatform.system};
        in
        pkgs.stdenv.mkDerivation {
          pname = "enbate7-engine";
          version = engineVersion;
          src = pkgs.fetchurl {
            url = "https://github.com/ggml-org/llama.cpp/releases/download/${engineVersion}/llama-${engineVersion}-bin-${build.name}.tar.gz";
            inherit (build) hash;
          };
          nativeBuildInputs = [ pkgs.autoPatchelfHook ];
          buildInputs = with pkgs; [
            openssl
            stdenv.cc.cc.lib
            vulkan-loader
          ];
          dontStrip = true;
          # It looks for its graphics and processor code beside itself.
          installPhase = ''
            mkdir -p $out/libexec/enbate7-engine
            rm -f libggml-rpc.so
            cp -a llama-server *.so* LICENSE $out/libexec/enbate7-engine/
          '';
          meta = {
            license = pkgs.lib.licenses.mit;
            platforms = pkgs.lib.platforms.linux;
          };
        };

      mkEnbate7 =
        pkgs:
        let
          lib = pkgs.lib;

          # Tools Enbate7 calls at runtime. Keeping them in the wrapper means a
          # Nix install pastes on Wayland and reads PipeWire sources without
          # asking the user to install the helpers separately.
          runtimeTools = with pkgs; [
            glib
            pipewire
            wl-clipboard
            wtype
            xdg-utils
          ];

          # Some desktop, X11 and Vulkan libraries are loaded with dlopen at
          # runtime, so patchelf cannot record them as NEEDED entries.
          runtimeLibraries = with pkgs; [
            libGL
            libXcomposite
            libXcursor
            libXdamage
            libXext
            libXfixes
            libXi
            libXinerama
            libXrandr
            libXrender
            libXxf86vm
            libx11
            libxcb
            libxkbcommon
            libxshmfence
            vulkan-loader
            wayland
          ];
        in
        pkgs.rustPlatform.buildRustPackage {
          pname = "enbate7";
          inherit version;

          src = lib.fileset.toSource {
            root = ./.;
            fileset = lib.fileset.unions [
              ./Cargo.lock
              ./Cargo.toml
              ./LICENSE
              ./THIRD_PARTY_NOTICES.md
              ./app
              ./assets
              ./build.rs
              ./crates
              ./docs/images/output.png
              ./native
              ./packaging/linux/icons
              ./resources
              ./skills
              ./src
              ./tests/keyboard_layout.rs
              ./vendor/tinyasr
            ];
          };

          cargoLock = {
            lockFile = ./Cargo.lock;
            outputHashes = {
              "rune-0.0.1" = "sha256-FYfNc7B1JPNjSvM4Ars/Hkoz1ysXtpIydR6kRg/oCEE=";
              "transcribe-cpp-0.6.0" = "sha256-BSVlIvzY3bTPEZNY4VOZHfoWrwkWM644ls/diJ+9VCo=";
              "transcribe-rs-0.3.11" = "sha256-MJJiug3LfbKsuHcL2+LJk95+j5kk/MWzb5ihdBlHLmE=";
            };
          };

          # Tests need audio hardware, fixtures and desktop sessions; package
          # builds only compile the executable.
          doCheck = false;

          # ninja's setup hooks would take over both cargoBuildHook and
          # cargoInstallHook; transcribe-cpp-sys drives CMake itself.
          dontUseNinjaBuild = true;
          dontUseNinjaInstall = true;

          nativeBuildInputs = with pkgs; [
            clang
            cmake
            makeWrapper
            ninja
            pkg-config
            python3
            shaderc
            wayland-scanner
          ];

          buildInputs = with pkgs; [
            alsa-lib
            dbus
            fontconfig
            freetype
            libGL
            libx11
            libxcb
            libXcomposite
            libXcursor
            libXdamage
            libXext
            libXfixes
            libXi
            libXinerama
            libxkbcommon
            libXrandr
            libXrender
            libxshmfence
            libXxf86vm
            openblas
            openssl
            spirv-headers
            vulkan-headers
            vulkan-loader
            wayland
            wayland-protocols
          ];

          env = {
            # Keep the C/C++ and ggml code runnable on every CPU the published
            # Linux build supports, not only the machine that builds it.
            TRANSCRIBE_CMAKE_ARGS = "-DGGML_NATIVE=OFF -DTRANSCRIBE_USE_SYSTEM_BLAS=OFF";
            CMAKE_ARGS = "-DGGML_VULKAN_SHADER_TYPES=f32,f16,q8_0,q5_0 -DGGML_VULKAN_MUL_MAT_ID=OFF";
            OPENSSL_NO_VENDOR = "1";
          };

          postFixup = ''
            # Keep the real executable named enbate7 and the wrapper at the
            # command people run. src/linux/login_item.rs finds the wrapper from
            # this layout, so launch at login goes through it too. The updater
            # checks the canonical executable path, which stays inside
            # /nix/store either way.
            mkdir -p $out/libexec/enbate7
            mv $out/bin/enbate7 $out/libexec/enbate7/enbate7
            makeWrapper $out/libexec/enbate7/enbate7 $out/bin/enbate7 \
              --prefix LD_LIBRARY_PATH : ${lib.makeLibraryPath runtimeLibraries} \
              --set ENBATE7_LLAMA_SERVER ${mkEngine pkgs}/libexec/enbate7-engine/llama-server \
              --prefix PATH : ${lib.makeBinPath runtimeTools}

            install -Dm644 -t $out/share/licenses/enbate7 LICENSE THIRD_PARTY_NOTICES.md

            mkdir -p $out/share/applications
            cat > $out/share/applications/io.github.iknevo.oolha.desktop <<EOF
            [Desktop Entry]
            Type=Application
            Name=Enbate7
            Comment=Speak Egyptian Arabic, type English
            Exec=enbate7
            Icon=io.github.iknevo.oolha
            Terminal=false
            Categories=Utility;Accessibility;
            StartupWMClass=io.github.iknevo.oolha
            X-KDE-DBUS-Restricted-Interfaces=org.kde.KWin.ScreenShot2
            EOF

            while IFS= read -r icon; do
              relative="''${icon#packaging/linux/icons/}"
              install -Dm644 "$icon" "$out/share/icons/$relative"
            done < <(find packaging/linux/icons -type f -name '*.png')
          '';

          meta = {
            description = "Egyptian Arabic dictation that types clean English";
            homepage = "https://iknevo.github.io/enbate7/";
            license = lib.licenses.mit;
            mainProgram = "enbate7";
            platforms = lib.platforms.linux;
          };
        };

      mkDevShell =
        pkgs:
        pkgs.mkShell {
          inputsFrom = [ (mkEnbate7 pkgs) ];
          packages = with pkgs; [
            cargo
            clippy
            file
            jq
            rustc
            rustfmt
          ];
        };
    in
    {
      packages = forAllSystems (pkgs: {
        default = mkEnbate7 pkgs;
        enbate7 = self.packages.${pkgs.stdenv.hostPlatform.system}.default;
        engine = mkEngine pkgs;
      });

      apps = forAllSystems (
        pkgs:
        let
          package = self.packages.${pkgs.stdenv.hostPlatform.system}.default;
        in
        {
          default = {
            type = "app";
            program = "${package}/bin/enbate7";
            meta.description = "Run Enbate7";
          };
        }
      );

      devShells = forAllSystems (pkgs: {
        default = mkDevShell pkgs;
      });

      formatter = forAllSystems (pkgs: pkgs.nixfmt);
    };
}
